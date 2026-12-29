//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/merge.h`
//! (with generic fallback routines from `modules/video_filter/deinterlace/merge.c`).
//!
//! Merge (line blending) routines and callback table for the VLC deinterlacer.
//!
//! Upstream copyright & license:
//! Copyright (C) 2011 VLC authors and VideoLAN
//! Authors: Sam Hocevar <sam@zoy.org> (generic C routine),
//!          Sigmund Augdal Helberg <sigmunau@videolan.org> (MMXEXT, 3DNow, SSE2),
//!          Eric Petit <eric.petit@lapsus.org> (Altivec),
//!          Rémi Denis-Courmont (ARM NEON).
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Header-guard equivalent constant from `VLC_DEINTERLACE_MERGE_H`.
pub const VLC_DEINTERLACE_MERGE_H: bool = true;

/// Binary order of magnitude index for element sizes in [`DeinterlaceFunctions::merges`].
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum MergeElementOrder {
    /// 8-bit pixels (`1 << 0` = 1 byte per element).
    Bits8 = 0,
    /// 16-bit pixels (`1 << 1` = 2 bytes per element).
    Bits16 = 1,
}

impl MergeElementOrder {
    /// Number of bytes per pixel element (`1` for 8-bit, `2` for 16-bit).
    pub const fn bytes_per_element(self) -> usize {
        1usize << (self as usize)
    }

    /// Converts a raw binary order-of-magnitude index (`0` or `1`) into [`MergeElementOrder`].
    pub fn from_index(index: usize) -> VlcResult<Self> {
        match index {
            0 => Ok(Self::Bits8),
            1 => Ok(Self::Bits16),
            _ => Err(VlcError::InvalidArg(format!(
                "unsupported merge element order index: {index} (expected 0 for 8-bit or 1 for 16-bit)"
            ))),
        }
    }
}

/// Callback type for averaging two vectors (`merge_cb`).
///
/// Computes the element-wise rounded average of `s1` and `s2` into `dest`,
/// processing `len` bytes.
///
/// Matches C signature:
/// `typedef void (*merge_cb)(void *d, const void *s1, const void *s2, size_t len);`
pub type MergeCb = fn(dest: &mut [u8], s1: &[u8], s2: &[u8], len: usize);

/// Deinterlacing optimisation callbacks (`struct deinterlace_functions`).
#[derive(Copy, Clone, Debug)]
pub struct DeinterlaceFunctions {
    /// Element-wise vector average callbacks.
    ///
    /// Indexed by the binary order of magnitude of the element size in bytes:
    /// `0` for 8-bit, `1` for 16-bit.
    pub merges: [MergeCb; 2],
}

impl Default for DeinterlaceFunctions {
    fn default() -> Self {
        Self::generic()
    }
}

impl DeinterlaceFunctions {
    /// Returns a [`DeinterlaceFunctions`] table populated with the generic pure-Rust routines.
    pub const fn generic() -> Self {
        Self {
            merges: [merge_8bit_generic, merge_16bit_generic],
        }
    }

    /// Returns the callback for the given element order (`Bits8` or `Bits16`).
    pub const fn callback(&self, order: MergeElementOrder) -> MergeCb {
        self.merges[order as usize]
    }

    /// Invokes the appropriate merge callback for `order` on `dest`, `s1`, `s2`.
    pub fn merge(
        &self,
        order: MergeElementOrder,
        dest: &mut [u8],
        s1: &[u8],
        s2: &[u8],
        i_bytes: usize,
    ) {
        (self.merges[order as usize])(dest, s1, s2, i_bytes);
    }

    /// Validates arguments (`i_bytes > 0` and sufficient buffer lengths) and invokes
    /// the merge callback selected by binary order-of-magnitude `order_idx` (`0` or `1`).
    pub fn try_merge(
        &self,
        order_idx: usize,
        dest: &mut [u8],
        s1: &[u8],
        s2: &[u8],
        i_bytes: usize,
    ) -> VlcResult<()> {
        let order = MergeElementOrder::from_index(order_idx)?;
        validate_merge_buffers(dest, s1, s2, i_bytes)?;
        self.merge(order, dest, s1, s2, i_bytes);
        Ok(())
    }
}

/// Validates the upstream `Merge()` preconditions (`i_bytes > 0` and buffers cover `i_bytes`).
fn validate_merge_buffers(dest: &[u8], s1: &[u8], s2: &[u8], i_bytes: usize) -> VlcResult<()> {
    if i_bytes == 0 {
        return Err(VlcError::InvalidArg(
            "merge byte count must be greater than zero".to_string(),
        ));
    }
    if dest.len() < i_bytes || s1.len() < i_bytes || s2.len() < i_bytes {
        return Err(VlcError::InvalidArg(format!(
            "merge buffers too small for {i_bytes} bytes (dest={}, s1={}, s2={})",
            dest.len(),
            s1.len(),
            s2.len()
        )));
    }
    Ok(())
}

/// Invokes a [`MergeCb`] directly (functional equivalent of the upstream `Merge` macro).
#[inline]
pub fn merge_call(cb: MergeCb, dest: &mut [u8], s1: &[u8], s2: &[u8], i_bytes: usize) {
    cb(dest, s1, s2, i_bytes);
}

/// Generic routine to blend 8-bit pixels from two picture lines (`Merge8BitGeneric`).
///
/// Computes the element-wise rounded average `((a + b + 1) >> 1)` for up to
/// `i_bytes` bytes (clamped to the shortest slice length for memory safety).
#[inline]
pub fn merge_8bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8], i_bytes: usize) {
    let n = i_bytes.min(dest.len()).min(s1.len()).min(s2.len());
    for ((d, &a), &b) in dest[..n].iter_mut().zip(&s1[..n]).zip(&s2[..n]) {
        *d = (((a as u16) + (b as u16) + 1) >> 1) as u8;
    }
}

/// Generic routine to blend 16-bit pixels from two picture lines (`Merge16BitGeneric`).
///
/// Interprets each pair of bytes in native endianness as a `u16` pixel and computes
/// the element-wise rounded average `((a + b + 1) >> 1)` for `i_bytes / 2` words
/// (clamped to the shortest slice length). Any trailing odd byte is left untouched,
/// matching upstream `i_words = i_bytes / 2`.
#[inline]
pub fn merge_16bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8], i_bytes: usize) {
    let usable_bytes = (i_bytes.min(dest.len()).min(s1.len()).min(s2.len()) / 2) * 2;
    for ((d_chunk, s1_chunk), s2_chunk) in dest[..usable_bytes]
        .chunks_exact_mut(2)
        .zip(s1[..usable_bytes].chunks_exact(2))
        .zip(s2[..usable_bytes].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([s1_chunk[0], s1_chunk[1]]);
        let b = u16::from_ne_bytes([s2_chunk[0], s2_chunk[1]]);
        let avg = (((a as u32) + (b as u32) + 1) >> 1) as u16;
        d_chunk.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// Safe typed helper that blends 16-bit `u16` scanlines directly without byte-reinterpretation.
#[inline]
pub fn merge_16bit_words(dest: &mut [u16], s1: &[u16], s2: &[u16], i_words: usize) {
    let n = i_words.min(dest.len()).min(s1.len()).min(s2.len());
    for ((d, &a), &b) in dest[..n].iter_mut().zip(&s1[..n]).zip(&s2[..n]) {
        *d = (((a as u32) + (b as u32) + 1) >> 1) as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_8bit_generic_rounding_and_bounds() {
        let s1 = [0u8, 1, 100, 254, 255, 42];
        let s2 = [0u8, 2, 101, 255, 255, 99];
        let mut dest = [0xAAu8; 6];

        // Blend only the first 5 bytes; the 6th byte must remain untouched.
        merge_8bit_generic(&mut dest, &s1, &s2, 5);
        assert_eq!(dest, [0, 2, 101, 255, 255, 0xAA]);
    }

    #[test]
    fn test_merge_16bit_generic_rounding_and_odd_byte_length() {
        let words_a: [u16; 4] = [0, 1, 30_000, u16::MAX];
        let words_b: [u16; 4] = [0, 2, 30_001, u16::MAX];

        let mut s1 = Vec::with_capacity(8);
        let mut s2 = Vec::with_capacity(8);
        for &w in &words_a {
            s1.extend_from_slice(&w.to_ne_bytes());
        }
        for &w in &words_b {
            s2.extend_from_slice(&w.to_ne_bytes());
        }

        let mut dest = [0xFFu8; 8];
        // Pass 7 bytes -> 7 / 2 = 3 words blended, last 2 bytes remain 0xFF.
        merge_16bit_generic(&mut dest, &s1, &s2, 7);

        let out_words: Vec<u16> = dest
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out_words, vec![0, 2, 30_001, 0xFFFF]);

        // Also verify full 8-byte blend including u16::MAX saturation without overflow.
        dest.fill(0);
        merge_16bit_generic(&mut dest, &s1, &s2, 8);
        let full_words: Vec<u16> = dest
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(full_words, vec![0, 2, 30_001, u16::MAX]);
    }

    #[test]
    fn test_deinterlace_functions_table_and_validation() {
        assert!(VLC_DEINTERLACE_MERGE_H);
        assert_eq!(MergeElementOrder::Bits8.bytes_per_element(), 1);
        assert_eq!(MergeElementOrder::Bits16.bytes_per_element(), 2);

        let funcs = DeinterlaceFunctions::default();
        let mut dest = [0u8; 4];
        let s1 = [10u8, 20, 30, 40];
        let s2 = [20u8, 30, 40, 50];

        assert!(funcs.try_merge(0, &mut dest, &s1, &s2, 4).is_ok());
        assert_eq!(dest, [15, 25, 35, 45]);

        // Invalid order index
        assert!(matches!(
            funcs.try_merge(2, &mut dest, &s1, &s2, 4),
            Err(VlcError::InvalidArg(_))
        ));
        // Zero byte count rejected by try_merge
        assert!(matches!(
            funcs.try_merge(0, &mut dest, &s1, &s2, 0),
            Err(VlcError::InvalidArg(_))
        ));
        // Undersized buffer rejected by try_merge
        assert!(matches!(
            funcs.try_merge(0, &mut dest, &s1, &s2, 8),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_merge_16bit_words_helper_and_merge_call() {
        let mut dest = [0u16; 3];
        merge_16bit_words(&mut dest, &[100, 101, 65534], &[200, 102, 65535], 3);
        assert_eq!(dest, [150, 102, 65535]);

        let funcs = DeinterlaceFunctions::generic();
        let mut out = [0u8; 2];
        merge_call(funcs.callback(MergeElementOrder::Bits8), &mut out, &[10, 20], &[11, 21], 2);
        assert_eq!(out, [11, 21]);
    }
}
