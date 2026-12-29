//! Pure-Rust port of `videolan/vlc` `include/vlc_common.h`.
//!
//! Upstream source: `videolan/vlc/include/vlc_common.h`
//! Copyright (C) 1998-2011 VLC authors and VideoLAN
//! Authors: Samuel Hocevar, Vincent Seguin, Gildas Bazin, Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream VideoLAN provenance.

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Basic types & FourCC / TwoCC helpers
// ---------------------------------------------------------------------------

/// Alias matching C `vlc_fourcc_t`.
pub type VlcFourccT = VlcFourcc;

/// Constructs a `VlcFourcc` from four ASCII/byte components, matching `VLC_FOURCC(a, b, c, d)`.
///
/// The resulting integer stores `a` at byte offset 0, `b` at 1, `c` at 2, and `d` at 3
/// in native memory order.
#[inline]
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    #[cfg(target_endian = "big")]
    {
        VlcFourcc(
            (d as u32) | ((c as u32) << 8) | ((b as u32) << 16) | ((a as u32) << 24),
        )
    }
    #[cfg(not(target_endian = "big"))]
    {
        VlcFourcc(
            (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24),
        )
    }
}

/// Constructs a 16-bit TwoCC from two byte components, matching `VLC_TWOCC(a, b)`.
#[inline]
pub const fn vlc_twocc(a: u8, b: u8) -> u16 {
    #[cfg(target_endian = "big")]
    {
        (b as u16) | ((a as u16) << 8)
    }
    #[cfg(not(target_endian = "big"))]
    {
        (a as u16) | ((b as u16) << 8)
    }
}

/// Extracts the 4-character byte representation of a `VlcFourcc`, matching `vlc_fourcc_to_char`.
#[inline]
pub const fn vlc_fourcc_to_char(fcc: VlcFourcc) -> [u8; 4] {
    fcc.0.to_ne_bytes()
}

/// Writes the 4-character byte representation of `fcc` into `out`, matching `vlc_fourcc_to_char`.
#[inline]
pub fn vlc_fourcc_to_buf(fcc: VlcFourcc, out: &mut [u8; 4]) {
    *out = fcc.0.to_ne_bytes();
}

// ---------------------------------------------------------------------------
// Error codes
// ---------------------------------------------------------------------------

/// No error (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// Unspecified error (`VLC_EGENERIC` = `INT_MIN`).
pub const VLC_EGENERIC: i32 = i32::MIN;
/// Not enough memory (`VLC_ENOMEM` = `-ENOMEM`).
pub const VLC_ENOMEM: i32 = -12;
/// Timeout (`VLC_ETIMEOUT` = `-ETIMEDOUT`).
pub const VLC_ETIMEOUT: i32 = -110;
/// Not found (`VLC_ENOENT` = `-ENOENT`).
pub const VLC_ENOENT: i32 = -2;
/// Bad variable / argument value (`VLC_EINVAL` = `-EINVAL`).
pub const VLC_EINVAL: i32 = -22;
/// Operation forbidden (`VLC_EACCES` = `-EACCES`).
pub const VLC_EACCES: i32 = -13;
/// Operation not supported (`VLC_ENOTSUP` = `-ENOTSUP`).
pub const VLC_ENOTSUP: i32 = -95;

/// Converts a C-style VLC error status code into `VlcResult<()>`.
pub fn vlc_error_from_code(code: i32) -> VlcResult<()> {
    match code {
        VLC_SUCCESS => Ok(()),
        VLC_ENOMEM => Err(VlcError::NoMem),
        VLC_ETIMEOUT => Err(VlcError::Timeout),
        VLC_ENOENT => Err(VlcError::NotFound("entry not found".to_string())),
        VLC_EINVAL => Err(VlcError::InvalidArg("invalid argument".to_string())),
        VLC_EACCES => Err(VlcError::Io("permission denied".to_string())),
        VLC_ENOTSUP => Err(VlcError::Unsupported("operation not supported".to_string())),
        VLC_EGENERIC => Err(VlcError::Generic("unspecified error".to_string())),
        other => Err(VlcError::Generic(format!("error code {other}"))),
    }
}

/// Converts a `VlcError` into its nearest C-style VLC negative error code.
pub fn vlc_error_to_code(err: &VlcError) -> i32 {
    match err {
        VlcError::NoMem => VLC_ENOMEM,
        VlcError::Timeout => VLC_ETIMEOUT,
        VlcError::NoObj | VlcError::NoVar | VlcError::NotFound(_) => VLC_ENOENT,
        VlcError::BadVar | VlcError::InvalidArg(_) => VLC_EINVAL,
        VlcError::Unsupported(_) => VLC_ENOTSUP,
        VlcError::Generic(_) | VlcError::Io(_) | VlcError::Eof => VLC_EGENERIC,
    }
}

// ---------------------------------------------------------------------------
// Integer operations
// ---------------------------------------------------------------------------

/// Returns the maximum of `a` and `b`, matching `__MAX(a, b)`.
#[inline]
pub fn vlc_max<T: Ord>(a: T, b: T) -> T {
    if a > b { a } else { b }
}

/// Returns the minimum of `a` and `b`, matching `__MIN(a, b)`.
#[inline]
pub fn vlc_min<T: Ord>(a: T, b: T) -> T {
    if a < b { a } else { b }
}

/// Clips `v` into `[min, max]`, matching `VLC_CLIP(v, min, max)` (`__MIN(__MAX(v, min), max)`).
#[inline]
pub fn vlc_clip<T: Ord>(v: T, min: T, max: T) -> T {
    vlc_min(vlc_max(v, min), max)
}

/// Rounds `v` up to a multiple of `align`.
///
/// # Panics
/// Panics if `align` is not a power of two (matching upstream compile-time `diagnose_if`).
#[inline]
pub const fn vlc_align(v: usize, align: usize) -> usize {
    assert!(align.is_power_of_two(), "align must be power of 2");
    v.wrapping_add(align - 1) & !(align - 1)
}

/// Checked version of [`vlc_align`] returning `None` if `align` is not a power of two
/// or if rounding up overflows `usize`.
#[inline]
pub const fn vlc_align_checked(v: usize, align: usize) -> Option<usize> {
    if !align.is_power_of_two() {
        return None;
    }
    match v.checked_add(align - 1) {
        Some(sum) => Some(sum & !(align - 1)),
        None => None,
    }
}

/// Greatest common divisor for signed 64-bit integers, matching `GCD(a, b)`.
#[inline]
pub const fn gcd(mut a: i64, mut b: i64) -> i64 {
    while b != 0 {
        let c = a.wrapping_rem(b);
        a = b;
        b = c;
    }
    a
}

/// Greatest common divisor for unsigned 64-bit integers.
#[inline]
pub const fn ugcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Clips a signed 32-bit integer into `0..=255`, matching `clip_uint8_vlc`.
#[inline]
pub const fn clip_uint8_vlc(a: i32) -> u8 {
    if (a & !255) != 0 {
        if a < 0 { 0 } else { 255 }
    } else {
        a as u8
    }
}

// ---------------------------------------------------------------------------
// Bit operations
// ---------------------------------------------------------------------------

/// Trait unifying `ctz`, `parity`, and `vlc_popcount` across primitive integer types.
pub trait VlcBitOps: Copy {
    /// Counts trailing zero bits from the least significant bit (`ctz`).
    fn vlc_ctz(self) -> u32;
    /// Returns `0` if the number of set bits is even, `1` if odd (`parity`).
    fn vlc_parity(self) -> u32;
    /// Returns the number of set bits (`vlc_popcount`).
    fn vlc_popcount(self) -> u32;
}

impl VlcBitOps for u8 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        self.trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        self.count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        self.count_ones()
    }
}

impl VlcBitOps for i8 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        (self as u8).trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        (self as u8).count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        (self as u8).count_ones()
    }
}

impl VlcBitOps for u16 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        self.trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        self.count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        self.count_ones()
    }
}

impl VlcBitOps for i16 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        (self as u16).trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        (self as u16).count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        (self as u16).count_ones()
    }
}

impl VlcBitOps for u32 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        self.trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        self.count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        self.count_ones()
    }
}

impl VlcBitOps for i32 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        (self as u32).trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        (self as u32).count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        (self as u32).count_ones()
    }
}

impl VlcBitOps for u64 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        self.trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        self.count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        self.count_ones()
    }
}

impl VlcBitOps for i64 {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        (self as u64).trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        (self as u64).count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        (self as u64).count_ones()
    }
}

impl VlcBitOps for usize {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        self.trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        self.count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        self.count_ones()
    }
}

impl VlcBitOps for isize {
    #[inline]
    fn vlc_ctz(self) -> u32 {
        (self as usize).trailing_zeros()
    }
    #[inline]
    fn vlc_parity(self) -> u32 {
        (self as usize).count_ones() & 1
    }
    #[inline]
    fn vlc_popcount(self) -> u32 {
        (self as usize).count_ones()
    }
}

/// Counts trailing zero bits (`ctz(x)`).
#[inline]
pub fn ctz<T: VlcBitOps>(x: T) -> u32 {
    x.vlc_ctz()
}

/// Determines integer bit parity: `0` if even, `1` if odd (`parity(x)`).
#[inline]
pub fn parity<T: VlcBitOps>(x: T) -> u32 {
    x.vlc_parity()
}

/// Counts non-zero bits (`vlc_popcount(x)`).
#[inline]
pub fn vlc_popcount<T: VlcBitOps>(x: T) -> u32 {
    x.vlc_popcount()
}

/// Byte swap (16 bits), matching `vlc_bswap16`.
#[inline]
pub const fn vlc_bswap16(x: u16) -> u16 {
    x.swap_bytes()
}

/// Byte swap (32 bits), matching `vlc_bswap32`.
#[inline]
pub const fn vlc_bswap32(x: u32) -> u32 {
    x.swap_bytes()
}

/// Byte swap (64 bits), matching `vlc_bswap64`.
#[inline]
pub const fn vlc_bswap64(x: u64) -> u64 {
    x.swap_bytes()
}

// ---------------------------------------------------------------------------
// Overflowing arithmetic
// ---------------------------------------------------------------------------

/// Trait providing C-compatible overflowing addition and multiplication (`add_overflow` / `mul_overflow`).
pub trait VlcOverflowOps: Sized + Copy {
    /// Computes `self + rhs`, storing the wrapped sum in `res` and returning `true` on overflow.
    fn add_overflow(self, rhs: Self, res: &mut Self) -> bool;
    /// Computes `self * rhs`, storing the wrapped product in `res` and returning `true` on overflow.
    fn mul_overflow(self, rhs: Self, res: &mut Self) -> bool;
}

macro_rules! impl_overflow_ops {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl VlcOverflowOps for $ty {
                #[inline]
                fn add_overflow(self, rhs: Self, res: &mut Self) -> bool {
                    let (val, overflow) = self.overflowing_add(rhs);
                    *res = val;
                    overflow
                }

                #[inline]
                fn mul_overflow(self, rhs: Self, res: &mut Self) -> bool {
                    let (val, overflow) = self.overflowing_mul(rhs);
                    *res = val;
                    overflow
                }
            }
        )+
    };
}

impl_overflow_ops!(u8, u16, u32, u64, u128, usize);

/// Generic overflowing addition, matching `add_overflow(a, b, r)`.
/// Returns `true` if the sum overflowed, `false` otherwise.
#[inline]
pub fn add_overflow<T: VlcOverflowOps>(a: T, b: T, res: &mut T) -> bool {
    a.add_overflow(b, res)
}

/// Generic overflowing multiplication, matching `mul_overflow(a, b, r)`.
/// Returns `true` if the product overflowed, `false` otherwise.
#[inline]
pub fn mul_overflow<T: VlcOverflowOps>(a: T, b: T, res: &mut T) -> bool {
    a.mul_overflow(b, res)
}

/// Overflowing `u32` addition, matching `uadd_overflow`.
#[inline]
pub fn uadd_overflow(a: u32, b: u32, res: &mut u32) -> bool {
    a.add_overflow(b, res)
}

/// Overflowing `usize` addition, matching `uaddl_overflow`.
#[inline]
pub fn uaddl_overflow(a: usize, b: usize, res: &mut usize) -> bool {
    a.add_overflow(b, res)
}

/// Overflowing `u64` addition, matching `uaddll_overflow`.
#[inline]
pub fn uaddll_overflow(a: u64, b: u64, res: &mut u64) -> bool {
    a.add_overflow(b, res)
}

/// Overflowing `u32` multiplication, matching `umul_overflow`.
#[inline]
pub fn umul_overflow(a: u32, b: u32, res: &mut u32) -> bool {
    a.mul_overflow(b, res)
}

/// Overflowing `usize` multiplication, matching `umull_overflow`.
#[inline]
pub fn umull_overflow(a: usize, b: usize, res: &mut usize) -> bool {
    a.mul_overflow(b, res)
}

/// Overflowing `u64` multiplication, matching `umulll_overflow`.
#[inline]
pub fn umulll_overflow(a: u64, b: u64, res: &mut u64) -> bool {
    a.mul_overflow(b, res)
}

// ---------------------------------------------------------------------------
// Endianness & byte-slice read/write helpers
// ---------------------------------------------------------------------------

/// Converts 16-bit integer from host to network (big-endian) byte order (`hton16`).
#[inline]
pub const fn hton16(i: u16) -> u16 {
    i.to_be()
}

/// Converts 32-bit integer from host to network (big-endian) byte order (`hton32`).
#[inline]
pub const fn hton32(i: u32) -> u32 {
    i.to_be()
}

/// Converts 64-bit integer from host to network (big-endian) byte order (`hton64`).
#[inline]
pub const fn hton64(i: u64) -> u64 {
    i.to_be()
}

/// Converts 16-bit integer from network (big-endian) to host byte order (`ntoh16`).
#[inline]
pub const fn ntoh16(i: u16) -> u16 {
    u16::from_be(i)
}

/// Converts 32-bit integer from network (big-endian) to host byte order (`ntoh32`).
#[inline]
pub const fn ntoh32(i: u32) -> u32 {
    u32::from_be(i)
}

/// Converts 64-bit integer from network (big-endian) to host byte order (`ntoh64`).
#[inline]
pub const fn ntoh64(i: u64) -> u64 {
    u64::from_be(i)
}

/// Reads 16 bits in network (big-endian) byte order (`U16_AT` / `GetWBE`).
#[inline]
pub fn u16_at(p: &[u8]) -> u16 {
    u16::from_be_bytes([p[0], p[1]])
}

/// Reads 32 bits in network (big-endian) byte order (`U32_AT` / `GetDWBE`).
#[inline]
pub fn u32_at(p: &[u8]) -> u32 {
    u32::from_be_bytes([p[0], p[1], p[2], p[3]])
}

/// Reads 64 bits in network (big-endian) byte order (`U64_AT` / `GetQWBE`).
#[inline]
pub fn u64_at(p: &[u8]) -> u64 {
    u64::from_be_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]])
}

/// Reads 16 bits in big-endian order (`GetWBE`).
#[inline]
pub fn get_wbe(p: &[u8]) -> u16 {
    u16_at(p)
}

/// Reads 32 bits in big-endian order (`GetDWBE`).
#[inline]
pub fn get_dwbe(p: &[u8]) -> u32 {
    u32_at(p)
}

/// Reads 64 bits in big-endian order (`GetQWBE`).
#[inline]
pub fn get_qwbe(p: &[u8]) -> u64 {
    u64_at(p)
}

/// Reads 16 bits in little-endian order (`GetWLE`).
#[inline]
pub fn get_wle(p: &[u8]) -> u16 {
    u16::from_le_bytes([p[0], p[1]])
}

/// Reads 32 bits in little-endian order (`GetDWLE`).
#[inline]
pub fn get_dwle(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}

/// Reads 64 bits in little-endian order (`GetQWLE`).
#[inline]
pub fn get_qwle(p: &[u8]) -> u64 {
    u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]])
}

/// Writes 16 bits in network (big-endian) order (`SetWBE`).
#[inline]
pub fn set_wbe(p: &mut [u8], w: u16) {
    p[..2].copy_from_slice(&w.to_be_bytes());
}

/// Writes 32 bits in network (big-endian) order (`SetDWBE`).
#[inline]
pub fn set_dwbe(p: &mut [u8], dw: u32) {
    p[..4].copy_from_slice(&dw.to_be_bytes());
}

/// Writes 64 bits in network (big-endian) order (`SetQWBE`).
#[inline]
pub fn set_qwbe(p: &mut [u8], qw: u64) {
    p[..8].copy_from_slice(&qw.to_be_bytes());
}

/// Writes 16 bits in little-endian order (`SetWLE`).
#[inline]
pub fn set_wle(p: &mut [u8], w: u16) {
    p[..2].copy_from_slice(&w.to_le_bytes());
}

/// Writes 32 bits in little-endian order (`SetDWLE`).
#[inline]
pub fn set_dwle(p: &mut [u8], dw: u32) {
    p[..4].copy_from_slice(&dw.to_le_bytes());
}

/// Writes 64 bits in little-endian order (`SetQWLE`).
#[inline]
pub fn set_qwle(p: &mut [u8], qw: u64) {
    p[..8].copy_from_slice(&qw.to_le_bytes());
}

/// Bounds-checked big-endian 16-bit read.
pub fn try_u16_at(p: &[u8]) -> VlcResult<u16> {
    let bytes: [u8; 2] = p
        .get(..2)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 2 bytes".to_string()))?;
    Ok(u16::from_be_bytes(bytes))
}

/// Bounds-checked big-endian 32-bit read.
pub fn try_u32_at(p: &[u8]) -> VlcResult<u32> {
    let bytes: [u8; 4] = p
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 4 bytes".to_string()))?;
    Ok(u32::from_be_bytes(bytes))
}

/// Bounds-checked big-endian 64-bit read.
pub fn try_u64_at(p: &[u8]) -> VlcResult<u64> {
    let bytes: [u8; 8] = p
        .get(..8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 8 bytes".to_string()))?;
    Ok(u64::from_be_bytes(bytes))
}

/// Bounds-checked little-endian 16-bit read.
pub fn try_get_wle(p: &[u8]) -> VlcResult<u16> {
    let bytes: [u8; 2] = p
        .get(..2)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 2 bytes".to_string()))?;
    Ok(u16::from_le_bytes(bytes))
}

/// Bounds-checked little-endian 32-bit read.
pub fn try_get_dwle(p: &[u8]) -> VlcResult<u32> {
    let bytes: [u8; 4] = p
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 4 bytes".to_string()))?;
    Ok(u32::from_le_bytes(bytes))
}

/// Bounds-checked little-endian 64-bit read.
pub fn try_get_qwle(p: &[u8]) -> VlcResult<u64> {
    let bytes: [u8; 8] = p
        .get(..8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 8 bytes".to_string()))?;
    Ok(u64::from_le_bytes(bytes))
}

/// Bounds-checked big-endian 16-bit write.
pub fn try_set_wbe(p: &mut [u8], w: u16) -> VlcResult<()> {
    let dst = p
        .get_mut(..2)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 2 bytes".to_string()))?;
    dst.copy_from_slice(&w.to_be_bytes());
    Ok(())
}

/// Bounds-checked big-endian 32-bit write.
pub fn try_set_dwbe(p: &mut [u8], dw: u32) -> VlcResult<()> {
    let dst = p
        .get_mut(..4)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 4 bytes".to_string()))?;
    dst.copy_from_slice(&dw.to_be_bytes());
    Ok(())
}

/// Bounds-checked big-endian 64-bit write.
pub fn try_set_qwbe(p: &mut [u8], qw: u64) -> VlcResult<()> {
    let dst = p
        .get_mut(..8)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 8 bytes".to_string()))?;
    dst.copy_from_slice(&qw.to_be_bytes());
    Ok(())
}

/// Bounds-checked little-endian 16-bit write.
pub fn try_set_wle(p: &mut [u8], w: u16) -> VlcResult<()> {
    let dst = p
        .get_mut(..2)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 2 bytes".to_string()))?;
    dst.copy_from_slice(&w.to_le_bytes());
    Ok(())
}

/// Bounds-checked little-endian 32-bit write.
pub fn try_set_dwle(p: &mut [u8], dw: u32) -> VlcResult<()> {
    let dst = p
        .get_mut(..4)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 4 bytes".to_string()))?;
    dst.copy_from_slice(&dw.to_le_bytes());
    Ok(())
}

/// Bounds-checked little-endian 64-bit write.
pub fn try_set_qwle(p: &mut [u8], qw: u64) -> VlcResult<()> {
    let dst = p
        .get_mut(..8)
        .ok_or_else(|| VlcError::InvalidArg("buffer shorter than 8 bytes".to_string()))?;
    dst.copy_from_slice(&qw.to_le_bytes());
    Ok(())
}

// ---------------------------------------------------------------------------
// Rational reduction (`vlc_rational_t` & `vlc_ureduce`)
// ---------------------------------------------------------------------------

/// Reduces a fraction `(num / den)` so both numerator and denominator fit within `max`
/// (capped at `u32::MAX`), using continued-fraction approximation when exact reduction
/// exceeds `max`.
///
/// Matches upstream `vlc_ureduce` (adapted from libavcodec's `av_reduce`).
/// Returns `true` if the reduction is exact, `false` if approximated or saturated.
pub fn vlc_ureduce(
    dst_num: &mut u32,
    dst_den: &mut u32,
    mut num: u64,
    mut den: u64,
    mut max: u64,
) -> bool {
    let mut exact = true;

    if den == 0 {
        *dst_num = 0;
        *dst_den = 1;
        return true;
    }

    // Unsigned 64-bit GCD (upstream notes signed GCD is wrong above i64::MAX).
    let g = ugcd(num, den);
    num /= g;
    den /= g;

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

    if num > max || den > max {
        let mut a0_num: u64 = 0;
        let mut a0_den: u64 = 1;
        let mut a1_num: u64 = 1;
        let mut a1_den: u64 = 0;
        exact = false;

        loop {
            let x = num / den;
            if x > max {
                break;
            }
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);

            if a2n > max || a2d > max {
                break;
            }

            num %= den;

            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if num == 0 {
                break;
            }
            core::mem::swap(&mut num, &mut den);
        }

        num = a1_num;
        den = a1_den;

        // Saturate when the value is above `max`, matching av_reduce().
        if den == 0 {
            num = max;
            den = 1;
        }
    }

    *dst_num = num as u32;
    *dst_den = den as u32;

    exact
}

/// Convenience wrapper around [`vlc_ureduce`] returning `(exact, VlcRational)`.
pub fn vlc_ureduce_rational(num: u64, den: u64, max: u64) -> (bool, VlcRational) {
    let mut r_num = 0;
    let mut r_den = 1;
    let exact = vlc_ureduce(&mut r_num, &mut r_den, num, den, max);
    (exact, VlcRational::new(r_num, r_den))
}

// ---------------------------------------------------------------------------
// Allocation, string, i18n, and platform/license constants
// ---------------------------------------------------------------------------

/// Checks whether a string slice is empty, matching `EMPTY_STR`.
#[inline]
pub const fn empty_str(s: &str) -> bool {
    s.is_empty()
}

/// Checks whether an optional string is `None` or empty, matching `EMPTY_STR(ptr)`.
#[inline]
pub fn empty_opt_str(s: Option<&str>) -> bool {
    s.is_none_or(|v| v.is_empty())
}

/// Compile-time fixed array length, matching `ARRAY_SIZE(x)`.
#[inline]
pub const fn array_size<T, const N: usize>(_arr: &[T; N]) -> usize {
    N
}

/// Overflow-checked byte buffer allocation, matching `vlc_alloc(count, size)`.
pub fn vlc_alloc(count: usize, size: usize) -> VlcResult<Vec<u8>> {
    let total = count.checked_mul(size).ok_or(VlcError::NoMem)?;
    let mut buf = Vec::new();
    buf.try_reserve_exact(total).map_err(|_| VlcError::NoMem)?;
    buf.resize(total, 0);
    Ok(buf)
}

/// Overflow-checked byte buffer resize, matching `vlc_reallocarray(ptr, count, size)`.
pub fn vlc_reallocarray(buf: &mut Vec<u8>, count: usize, size: usize) -> VlcResult<()> {
    let total = count.checked_mul(size).ok_or(VlcError::NoMem)?;
    if total > buf.len() {
        buf.try_reserve(total - buf.len())
            .map_err(|_| VlcError::NoMem)?;
    }
    buf.resize(total, 0);
    Ok(())
}

/// Identity translation lookup matching `vlc_gettext` when no external gettext catalog is bound.
#[inline]
pub fn vlc_gettext(msgid: &str) -> &str {
    msgid
}

/// Plural-form translation selection matching `vlc_ngettext` default English rule.
#[inline]
pub fn vlc_ngettext<'a>(singular: &'a str, plural: &'a str, n: usize) -> &'a str {
    if n == 1 { singular } else { plural }
}

/// Context-qualified translation lookup helper, matching `vlc_pgettext_aux`.
#[inline]
pub fn vlc_pgettext_aux<'a>(ctx_with_id: &'a str, id: &'a str) -> &'a str {
    let tr = vlc_gettext(ctx_with_id);
    if core::ptr::eq(tr.as_bytes(), ctx_with_id.as_bytes()) {
        id
    } else {
        tr
    }
}

/// Context-qualified translation lookup, matching `vlc_pgettext(ctx, id)`.
#[inline]
pub fn vlc_pgettext<'a>(_ctx: &str, id: &'a str) -> &'a str {
    id
}

/// Returns the builder identity string (`VLC_CompileBy`).
#[inline]
pub const fn vlc_compile_by() -> &'static str {
    match option_env!("VLC_COMPILE_BY") {
        Some(v) => v,
        None => "mediastrike",
    }
}

/// Returns the build host string (`VLC_CompileHost`).
#[inline]
pub const fn vlc_compile_host() -> &'static str {
    match option_env!("VLC_COMPILE_HOST") {
        Some(v) => v,
        None => "localhost",
    }
}

/// Returns the compiler identifier string (`VLC_Compiler`).
#[inline]
pub const fn vlc_compiler() -> &'static str {
    match option_env!("VLC_COMPILER") {
        Some(v) => v,
        None => "rustc",
    }
}

/// Native directory separator character (`DIR_SEP_CHAR`).
#[cfg(windows)]
pub const DIR_SEP_CHAR: char = '\\';
/// Native directory separator string (`DIR_SEP`).
#[cfg(windows)]
pub const DIR_SEP: &str = "\\";
/// Native search-path separator character (`PATH_SEP_CHAR`).
#[cfg(windows)]
pub const PATH_SEP_CHAR: char = ';';
/// Native search-path separator string (`PATH_SEP`).
#[cfg(windows)]
pub const PATH_SEP: &str = ";";

/// Native directory separator character (`DIR_SEP_CHAR`).
#[cfg(not(windows))]
pub const DIR_SEP_CHAR: char = '/';
/// Native directory separator string (`DIR_SEP`).
#[cfg(not(windows))]
pub const DIR_SEP: &str = "/";
/// Native search-path separator character (`PATH_SEP_CHAR`).
#[cfg(not(windows))]
pub const PATH_SEP_CHAR: char = ':';
/// Native search-path separator string (`PATH_SEP`).
#[cfg(not(windows))]
pub const PATH_SEP: &str = ":";

/// Standard VideoLAN warranty/license banner (`LICENSE_MSG`).
pub const LICENSE_MSG: &str = "This program comes with NO WARRANTY, to the extent permitted by \
law.\nYou may redistribute it under the terms of the GNU General \
Public License;\nsee the file named COPYING for details.\n\
Written by the VideoLAN team; see the AUTHORS file.\n";

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fourcc_and_twocc() {
        let fcc = vlc_fourcc(b'h', b'2', b'6', b'4');
        assert_eq!(vlc_fourcc_to_char(fcc), *b"h264");
        #[cfg(not(target_endian = "big"))]
        assert_eq!(fcc, VlcFourcc::from_bytes(*b"h264"));

        let mut buf = [0u8; 4];
        vlc_fourcc_to_buf(fcc, &mut buf);
        assert_eq!(&buf, b"h264");

        let tcc = vlc_twocc(b'M', b'P');
        assert_eq!(tcc.to_ne_bytes(), *b"MP");
    }

    #[test]
    fn test_intops_and_bitops() {
        assert_eq!(vlc_max(3, 7), 7);
        assert_eq!(vlc_min(3, 7), 3);
        assert_eq!(vlc_clip(-5, 0, 10), 0);
        assert_eq!(vlc_clip(5, 0, 10), 5);
        assert_eq!(vlc_clip(15, 0, 10), 10);

        assert_eq!(vlc_align(0, 16), 0);
        assert_eq!(vlc_align(17, 16), 32);
        assert_eq!(vlc_align_checked(17, 16), Some(32));
        assert_eq!(vlc_align_checked(17, 12), None);
        assert_eq!(vlc_align_checked(usize::MAX, 16), None);

        assert_eq!(gcd(1920, 1080), 120);
        assert_eq!(clip_uint8_vlc(-100), 0);
        assert_eq!(clip_uint8_vlc(128), 128);
        assert_eq!(clip_uint8_vlc(300), 255);

        assert_eq!(ctz(0b1010_0000u32), 5);
        assert_eq!(parity(0b1010u32), 0);
        assert_eq!(parity(0b1011u32), 1);
        assert_eq!(vlc_popcount(-1i8), 8);
        assert_eq!(vlc_popcount(-1i16), 16);

        assert_eq!(vlc_bswap16(0x1234), 0x3412);
        assert_eq!(vlc_bswap32(0x1234_5678), 0x7856_3412);
        assert_eq!(vlc_bswap64(0x0102_0304_0506_0708), 0x0807_0605_0403_0201);
    }

    #[test]
    fn test_overflow_and_endian_rw() {
        let mut sum32 = 0u32;
        assert!(!add_overflow(10, 20, &mut sum32));
        assert_eq!(sum32, 30);
        assert!(add_overflow(u32::MAX, 1, &mut sum32));
        assert_eq!(sum32, 0);

        let mut prod64 = 0u64;
        assert!(!mul_overflow(1_000_000, 2_000_000, &mut prod64));
        assert_eq!(prod64, 2_000_000_000_000);
        assert!(mul_overflow(u64::MAX / 2 + 1, 2, &mut prod64));

        assert_eq!(ntoh16(hton16(0xABCD)), 0xABCD);
        assert_eq!(ntoh32(hton32(0x1234_5678)), 0x1234_5678);
        assert_eq!(ntoh64(hton64(0x0123_4567_89AB_CDEF)), 0x0123_4567_89AB_CDEF);

        let mut buf = [0u8; 8];
        set_wbe(&mut buf, 0x1234);
        assert_eq!(u16_at(&buf), 0x1234);
        set_dwle(&mut buf, 0xDEAD_BEEF);
        assert_eq!(get_dwle(&buf), 0xDEAD_BEEF);
        assert_eq!(get_dwbe(&buf), 0xEFBE_ADDE);
        set_qwbe(&mut buf, 0x0102_0304_0506_0708);
        assert_eq!(u64_at(&buf), 0x0102_0304_0506_0708);
        set_qwle(&mut buf, 0x0102_0304_0506_0708);
        assert_eq!(get_qwle(&buf), 0x0102_0304_0506_0708);

        assert!(try_u32_at(&[1, 2, 3]).is_err());
        assert!(try_set_qwle(&mut [0u8; 4], 42).is_err());
    }

    #[test]
    fn test_vlc_ureduce() {
        let (exact, rat) = vlc_ureduce_rational(1920, 1080, 0);
        assert!(exact);
        assert_eq!(rat, VlcRational::new(16, 9));

        // Zero denominator returns 0/1 and exact=true
        let (exact_zero, rat_zero) = vlc_ureduce_rational(42, 0, 100);
        assert!(exact_zero);
        assert_eq!(rat_zero, VlcRational::new(0, 1));

        // Continued-fraction approximation when exceeding max
        let (exact_approx, rat_approx) = vlc_ureduce_rational(314159, 100000, 100);
        assert!(!exact_approx);
        assert_eq!(rat_approx, VlcRational::new(22, 7));

        // Saturation when fraction > max
        let (exact_sat, rat_sat) = vlc_ureduce_rational(1000, 1, 100);
        assert!(!exact_sat);
        assert_eq!(rat_sat, VlcRational::new(100, 1));

        // Values above i64::MAX reduce accurately with unsigned GCD
        let big = (i64::MAX as u64) + 1; // 2^63
        let (exact_big, rat_big) = vlc_ureduce_rational(big, big / 2, 0);
        assert!(exact_big);
        assert_eq!(rat_big, VlcRational::new(2, 1));
    }

    #[test]
    fn test_errors_alloc_and_misc() {
        assert!(vlc_error_from_code(VLC_SUCCESS).is_ok());
        assert_eq!(vlc_error_from_code(VLC_ENOMEM), Err(VlcError::NoMem));
        assert_eq!(vlc_error_from_code(VLC_ETIMEOUT), Err(VlcError::Timeout));
        assert_eq!(vlc_error_to_code(&VlcError::NoMem), VLC_ENOMEM);
        assert_eq!(vlc_error_to_code(&VlcError::InvalidArg("x".into())), VLC_EINVAL);

        let mut buf = vlc_alloc(4, 8).expect("small alloc should succeed");
        assert_eq!(buf.len(), 32);
        vlc_reallocarray(&mut buf, 8, 8).expect("realloc should succeed");
        assert_eq!(buf.len(), 64);
        assert_eq!(vlc_alloc(usize::MAX, 2), Err(VlcError::NoMem));

        assert!(empty_str(""));
        assert!(!empty_str("vlc"));
        assert!(empty_opt_str(None));
        assert!(empty_opt_str(Some("")));
        assert!(!empty_opt_str(Some("x")));

        let arr = [10, 20, 30];
        assert_eq!(array_size(&arr), 3);
        assert_eq!(vlc_ngettext("item", "items", 1), "item");
        assert_eq!(vlc_ngettext("item", "items", 2), "items");
        assert_eq!(vlc_pgettext_aux("menu\x04Open", "Open"), "Open");
        assert!(LICENSE_MSG.contains("VideoLAN"));
    }
}
