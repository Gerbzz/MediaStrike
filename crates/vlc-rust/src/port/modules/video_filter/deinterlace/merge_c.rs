//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/merge.c`.
//!
//! Merge (line blending) routines for the VLC deinterlacer.
//!
//! # Provenance & License
//! - Upstream file: `modules/video_filter/deinterlace/merge.c`
//! - Upstream copyright: Copyright (C) 2011 VLC authors and VideoLAN
//! - Upstream authors: Sam Hocevar (generic C routine),
//!   Sigmund Augdal Helberg (MMXEXT, 3DNow, SSE2), Eric Petit (Altivec)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use crate::prelude::*;

/// Function pointer type matching upstream `merge_cb` (`merge.h`) for line-blending
/// routines operating on byte buffers.
pub type MergeFn = fn(&mut [u8], &[u8], &[u8], usize);

/// Generic routine to blend 8-bit pixels from two picture lines.
///
/// Direct safe-Rust port of `Merge8BitGeneric`:
/// computes the element-wise rounded average `((s1 + s2 + 1) >> 1)` for `bytes`
/// bytes (clamped to the shortest slice length to guarantee memory safety).
pub fn merge_8bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) {
    let count = bytes.min(dest.len()).min(s1.len()).min(s2.len());
    for ((d, &a), &b) in dest[..count]
        .iter_mut()
        .zip(&s1[..count])
        .zip(&s2[..count])
    {
        *d = ((u16::from(a) + u16::from(b) + 1) >> 1) as u8;
    }
}

/// Generic routine to blend 16-bit pixels from two picture lines.
///
/// Direct safe-Rust port of `Merge16BitGeneric`:
/// processes `bytes / 2` native-endian 16-bit words (clamped to the shortest
/// slice length), computing `((s1 + s2 + 1) >> 1)` in `u32` arithmetic to avoid
/// overflow. Trailing odd bytes are left untouched, matching upstream C.
pub fn merge_16bit_generic(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) {
    let words = bytes.min(dest.len()).min(s1.len()).min(s2.len()) / 2;
    let byte_len = words * 2;
    for ((d, sa), sb) in dest[..byte_len]
        .chunks_exact_mut(2)
        .zip(s1[..byte_len].chunks_exact(2))
        .zip(s2[..byte_len].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([sa[0], sa[1]]);
        let b = u16::from_ne_bytes([sb[0], sb[1]]);
        let avg = ((u32::from(a) + u32::from(b) + 1) >> 1) as u16;
        d.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// Typed 16-bit word-slice variant of [`merge_16bit_generic`].
///
/// Blends `words` 16-bit samples from `s1` and `s2` into `dest` using
/// `((s1 + s2 + 1) >> 1)`.
pub fn merge_16bit_words(dest: &mut [u16], s1: &[u16], s2: &[u16], words: usize) {
    let count = words.min(dest.len()).min(s1.len()).min(s2.len());
    for ((d, &a), &b) in dest[..count]
        .iter_mut()
        .zip(&s1[..count])
        .zip(&s2[..count])
    {
        *d = ((u32::from(a) + u32::from(b) + 1) >> 1) as u16;
    }
}

/// In-place 8-bit line blend (`dest_s1[i] = (dest_s1[i] + s2[i] + 1) >> 1`).
///
/// Covers upstream callers that pass the same buffer as `_p_dest` and `_p_s1`.
pub fn merge_8bit_in_place(dest_s1: &mut [u8], s2: &[u8], bytes: usize) {
    let count = bytes.min(dest_s1.len()).min(s2.len());
    for (d, &b) in dest_s1[..count].iter_mut().zip(&s2[..count]) {
        *d = ((u16::from(*d) + u16::from(b) + 1) >> 1) as u8;
    }
}

/// In-place 16-bit line blend (`dest_s1[w] = (dest_s1[w] + s2[w] + 1) >> 1`).
///
/// Covers upstream callers that pass the same buffer as `_p_dest` and `_p_s1`.
pub fn merge_16bit_in_place(dest_s1: &mut [u8], s2: &[u8], bytes: usize) {
    let words = bytes.min(dest_s1.len()).min(s2.len()) / 2;
    let byte_len = words * 2;
    for (d, sb) in dest_s1[..byte_len]
        .chunks_exact_mut(2)
        .zip(s2[..byte_len].chunks_exact(2))
    {
        let a = u16::from_ne_bytes([d[0], d[1]]);
        let b = u16::from_ne_bytes([sb[0], sb[1]]);
        let avg = ((u32::from(a) + u32::from(b) + 1) >> 1) as u16;
        d.copy_from_slice(&avg.to_ne_bytes());
    }
}

/// Bounds-checked wrapper around [`merge_8bit_generic`].
pub fn merge_8bit_checked(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) -> VlcResult<()> {
    if dest.len() < bytes || s1.len() < bytes || s2.len() < bytes {
        return Err(VlcError::InvalidArg(format!(
            "merge_8bit_checked requires {bytes} bytes (got dest={}, s1={}, s2={})",
            dest.len(),
            s1.len(),
            s2.len()
        )));
    }
    merge_8bit_generic(dest, s1, s2, bytes);
    Ok(())
}

/// Bounds-checked wrapper around [`merge_16bit_generic`].
pub fn merge_16bit_checked(dest: &mut [u8], s1: &[u8], s2: &[u8], bytes: usize) -> VlcResult<()> {
    if dest.len() < bytes || s1.len() < bytes || s2.len() < bytes {
        return Err(VlcError::InvalidArg(format!(
            "merge_16bit_checked requires {bytes} bytes (got dest={}, s1={}, s2={})",
            dest.len(),
            s1.len(),
            s2.len()
        )));
    }
    merge_16bit_generic(dest, s1, s2, bytes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_8bit_rounding_and_saturation() {
        let s1 = [0u8, 0, 1, 10, 254, 255, 99];
        let s2 = [0u8, 1, 2, 20, 255, 255, 77];
        let mut dest = [0xAAu8; 7];

        let merge: MergeFn = merge_8bit_generic;
        merge(&mut dest, &s1, &s2, 6);

        assert_eq!(dest, [0, 1, 2, 15, 255, 255, 0xAA]);
    }

    #[test]
    fn merge_16bit_rounding_and_odd_byte_truncation() {
        let words_a: [u16; 4] = [0, 1, 65_534, 65_535];
        let words_b: [u16; 4] = [1, 2, 65_535, 65_535];
        let mut bytes_a = Vec::with_capacity(9);
        let mut bytes_b = Vec::with_capacity(9);
        for (&a, &b) in words_a.iter().zip(words_b.iter()) {
            bytes_a.extend_from_slice(&a.to_ne_bytes());
            bytes_b.extend_from_slice(&b.to_ne_bytes());
        }
        bytes_a.push(0x11);
        bytes_b.push(0x22);

        let mut dest = vec![0x5Au8; 9];
        // Passing 7 bytes blends 7 / 2 = 3 words (6 bytes), leaving bytes 6..9 untouched.
        merge_16bit_generic(&mut dest, &bytes_a, &bytes_b, 7);

        let out0 = u16::from_ne_bytes([dest[0], dest[1]]);
        let out1 = u16::from_ne_bytes([dest[2], dest[3]]);
        let out2 = u16::from_ne_bytes([dest[4], dest[5]]);
        assert_eq!([out0, out1, out2], [1, 2, 65_535]);
        assert_eq!(&dest[6..], &[0x5A, 0x5A, 0x5A]);

        // Full 8-byte merge covers the 4th max-value word without overflow.
        merge_16bit_generic(&mut dest, &bytes_a, &bytes_b, 8);
        let out3 = u16::from_ne_bytes([dest[6], dest[7]]);
        assert_eq!(out3, 65_535);
        assert_eq!(dest[8], 0x5A);
    }

    #[test]
    fn merge_16bit_words_and_in_place() {
        let s1_words = [100u16, 200, 300];
        let s2_words = [101u16, 200, 303];
        let mut dest_words = [0u16; 3];
        merge_16bit_words(&mut dest_words, &s1_words, &s2_words, 3);
        assert_eq!(dest_words, [101, 200, 302]);

        let mut line8 = [10u8, 255, 0];
        merge_8bit_in_place(&mut line8, &[11u8, 255, 5], 3);
        assert_eq!(line8, [11, 255, 3]);

        let mut line16 = Vec::new();
        line16.extend_from_slice(&1000u16.to_ne_bytes());
        line16.extend_from_slice(&65_535u16.to_ne_bytes());
        let mut other16 = Vec::new();
        other16.extend_from_slice(&1001u16.to_ne_bytes());
        other16.extend_from_slice(&65_534u16.to_ne_bytes());
        merge_16bit_in_place(&mut line16, &other16, 4);
        assert_eq!(u16::from_ne_bytes([line16[0], line16[1]]), 1001);
        assert_eq!(u16::from_ne_bytes([line16[2], line16[3]]), 65_535);
    }

    #[test]
    fn checked_wrappers_validate_slice_lengths() {
        let mut dest = [0u8; 4];
        let s1 = [10u8; 4];
        let s2 = [20u8; 3];
        assert!(matches!(
            merge_8bit_checked(&mut dest, &s1, &s2, 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            merge_16bit_checked(&mut dest, &s1, &s2, 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(merge_8bit_checked(&mut dest, &s1, &s2, 3).is_ok());
        assert_eq!(dest, [15, 15, 15, 0]);
    }
}
