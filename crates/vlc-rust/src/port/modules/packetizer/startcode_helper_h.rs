//! Pure-Rust port of `videolan/vlc` `modules/packetizer/startcode_helper.h`.
//!
//! Copyright (C) 2016 VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;

/// 3-byte Annex B startcode prefix (`0x00 0x00 0x01`).
pub const ANNEXB_STARTCODE: [u8; 3] = [0x00, 0x00, 0x01];

/// Checks for an Annex B startcode (`0x00 0x00 0x01`) starting at `offset`,
/// `offset + 1`, `offset + 2`, or `offset + 3` within `data`.
///
/// Mirrors the `TRY_MATCH(p, a)` macro from `modules/packetizer/startcode_helper.h`.
/// Returns `None` if fewer than 6 bytes remain from `offset` or if no match is found.
#[inline]
pub fn try_match(data: &[u8], offset: usize) -> Option<usize> {
    let window = data.get(offset..offset.checked_add(6)?)?;
    if window[1] == 0 {
        if window[0] == 0 && window[2] == 1 {
            return Some(offset);
        }
        if window[2] == 0 && window[3] == 1 {
            return Some(offset + 1);
        }
    }
    if window[3] == 0 {
        if window[2] == 0 && window[4] == 1 {
            return Some(offset + 2);
        }
        if window[4] == 0 && window[5] == 1 {
            return Some(offset + 3);
        }
    }
    None
}

/// Searches `data` for the first Annex B startcode (`0x00 0x00 0x01`) using a
/// 16-byte block scan modeled on `startcode_FindAnnexB_SSE2` in
/// `modules/packetizer/startcode_helper.h`.
///
/// Returns the byte offset of the first `0x00 0x00 0x01` sequence, or `None`
/// if not present.
#[inline]
pub fn startcode_find_annex_b_sse2(data: &[u8]) -> Option<usize> {
    let len = data.len();
    if len < 3 {
        return None;
    }

    // Align to a 16-byte boundary first, matching upstream alignment behavior.
    let align_len = 16 - ((data.as_ptr() as usize) & 15);
    let first_end = align_len.min(len - 2);

    let mut i = 0;
    while i < first_end {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }

    // Process 16-byte blocks while at least 18 bytes remain from `i`, ensuring
    // `try_match(data, i + 12)` always has a full 6-byte window (`i + 18 <= len`).
    while i + 18 <= len {
        let block = &data[i..i + 16];
        let mut mask: u16 = 0;
        for (k, &byte) in block.iter().enumerate() {
            if byte == 0 {
                mask |= 1 << k;
            }
        }

        if (mask & 0x000F) != 0 {
            if let Some(pos) = try_match(data, i) {
                return Some(pos);
            }
        }
        if (mask & 0x00F0) != 0 {
            if let Some(pos) = try_match(data, i + 4) {
                return Some(pos);
            }
        }
        if (mask & 0x0F00) != 0 {
            if let Some(pos) = try_match(data, i + 8) {
                return Some(pos);
            }
        }
        if (mask & 0xF000) != 0 {
            if let Some(pos) = try_match(data, i + 12) {
                return Some(pos);
            }
        }

        i += 16;
    }

    // Scan remaining tail bytes.
    let tail_end = len - 2;
    while i < tail_end {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }

    None
}

/// Searches `data` for the first Annex B startcode (`0x00 0x00 0x01`) using the
/// 32-bit zero-in-word bit hack (`(x - 0x01010101) & (~x) & 0x80808080`),
/// mirroring `startcode_FindAnnexB_Bits` in `modules/packetizer/startcode_helper.h`.
///
/// Returns the byte offset of the first `0x00 0x00 0x01` sequence, or `None`
/// if not present.
#[inline]
pub fn startcode_find_annex_b_bits(data: &[u8]) -> Option<usize> {
    let len = data.len();
    if len < 3 {
        return None;
    }

    // Align to a 4-byte boundary first, matching upstream:
    // `const uint8_t *a = p + 4 - ((intptr_t)p & 3);`
    let align_len = 4 - ((data.as_ptr() as usize) & 3);
    let first_end = align_len.min(len - 2);

    let mut i = 0;
    while i < first_end {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }

    // Scan 4 bytes at a time while more than 6 bytes remain (`i < len - 6`),
    // matching `end -= 3; p < end` after the earlier `end -= 3`.
    let fast_end = len.saturating_sub(6);
    while i < fast_end {
        let word = u32::from_ne_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
        if (word.wrapping_sub(0x0101_0101) & !word & 0x8080_8080) != 0 {
            if let Some(pos) = try_match(data, i) {
                return Some(pos);
            }
        }
        i += 4;
    }

    // Scan remaining tail bytes up to `len - 3` inclusive.
    let tail_end = len - 2;
    while i < tail_end {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }

    None
}

/// Searches `data` for the first Annex B startcode (`0x00 0x00 0x01`),
/// mirroring `startcode_FindAnnexB` in `modules/packetizer/startcode_helper.h`.
#[inline]
pub fn startcode_find_annex_b(data: &[u8]) -> Option<usize> {
    if cfg!(target_feature = "sse2") {
        startcode_find_annex_b_sse2(data)
    } else {
        startcode_find_annex_b_bits(data)
    }
}

/// Subslice variant of [`startcode_find_annex_b`], returning `&data[pos..]`
/// starting at the first Annex B startcode (`0x00 0x00 0x01`), or `None`.
#[inline]
pub fn startcode_find_annex_b_slice(data: &[u8]) -> Option<&[u8]> {
    startcode_find_annex_b(data).map(|pos| &data[pos..])
}

/// Subslice variant of [`startcode_find_annex_b_bits`].
#[inline]
pub fn startcode_find_annex_b_bits_slice(data: &[u8]) -> Option<&[u8]> {
    startcode_find_annex_b_bits(data).map(|pos| &data[pos..])
}

/// Subslice variant of [`startcode_find_annex_b_sse2`].
#[inline]
pub fn startcode_find_annex_b_sse2_slice(data: &[u8]) -> Option<&[u8]> {
    startcode_find_annex_b_sse2(data).map(|pos| &data[pos..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_and_short_buffers() {
        assert_eq!(ANNEXB_STARTCODE, [0x00, 0x00, 0x01]);
        assert_eq!(startcode_find_annex_b(&[]), None);
        assert_eq!(startcode_find_annex_b(&[0x00]), None);
        assert_eq!(startcode_find_annex_b(&[0x00, 0x00]), None);
        assert_eq!(startcode_find_annex_b(&[0x00, 0x00, 0x02]), None);
        assert_eq!(startcode_find_annex_b(&[0x00, 0x00, 0x01]), Some(0));
        assert_eq!(startcode_find_annex_b(&[0x00, 0x00, 0x00, 0x01]), Some(1));
        assert_eq!(startcode_find_annex_b_sse2(&[0x00, 0x00, 0x01]), Some(0));
        assert_eq!(startcode_find_annex_b_bits(&[0x00, 0x00, 0x01]), Some(0));
    }

    #[test]
    fn test_bits_and_sse2_parity_across_alignments_and_offsets() {
        let mut backing = vec![0xAAu8; 80];
        for start_align in 0..16 {
            for len in 3..45 {
                for sc_pos in 0..=(len - 3) {
                    backing.fill(0xAA);
                    let slice = &mut backing[start_align..start_align + len];
                    slice[sc_pos] = 0x00;
                    slice[sc_pos + 1] = 0x00;
                    slice[sc_pos + 2] = 0x01;

                    let bits = startcode_find_annex_b_bits(slice);
                    let sse2 = startcode_find_annex_b_sse2(slice);
                    let auto = startcode_find_annex_b(slice);
                    assert_eq!(
                        bits,
                        Some(sc_pos),
                        "bits mismatch at align={start_align}, len={len}, sc_pos={sc_pos}"
                    );
                    assert_eq!(
                        sse2,
                        Some(sc_pos),
                        "sse2 mismatch at align={start_align}, len={len}, sc_pos={sc_pos}"
                    );
                    assert_eq!(auto, Some(sc_pos));
                }
            }
        }
    }

    #[test]
    fn test_false_positives_and_multiple_startcodes() {
        let data = [
            0x00, 0x01, 0x00, 0x00, 0x02, 0x00, 0x00, 0x03, // non-startcode zeros
            0xFF, 0x00, 0x00, 0x01, 0x67, 0x42, // first startcode at 9
            0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, // second startcode at 15
        ];

        assert_eq!(startcode_find_annex_b_bits(&data), Some(9));
        assert_eq!(startcode_find_annex_b_sse2(&data), Some(9));

        let first = startcode_find_annex_b_slice(&data).expect("first startcode");
        assert_eq!(&first[..4], &[0x00, 0x00, 0x01, 0x67]);

        let second = startcode_find_annex_b_slice(&first[3..]).expect("second startcode");
        assert_eq!(&second[..4], &[0x00, 0x00, 0x01, 0x68]);
        assert_eq!(startcode_find_annex_b_slice(&second[3..]), None);
    }

    #[test]
    fn test_try_match_positions() {
        assert_eq!(try_match(&[0x00, 0x00, 0x01, 0xAA, 0xBB], 0), None);
        assert_eq!(try_match(&[0x00, 0x00, 0x01, 0xAA, 0xBB, 0xCC], 0), Some(0));
        assert_eq!(try_match(&[0xFF, 0x00, 0x00, 0x01, 0xBB, 0xCC], 0), Some(1));
        assert_eq!(try_match(&[0xFF, 0xEE, 0x00, 0x00, 0x01, 0xCC], 0), Some(2));
        assert_eq!(try_match(&[0xFF, 0xEE, 0xDD, 0x00, 0x00, 0x01], 0), Some(3));
        assert_eq!(try_match(&[0x00, 0x00, 0x02, 0x00, 0x00, 0x02], 0), None);
        // Earliest match wins when both offset 0 and offset 3 match.
        assert_eq!(try_match(&[0x00, 0x00, 0x01, 0x00, 0x00, 0x01], 0), Some(0));
    }
}
