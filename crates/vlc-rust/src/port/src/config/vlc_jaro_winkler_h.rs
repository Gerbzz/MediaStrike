//! Pure-Rust port of upstream `videolan/vlc` header `src/config/vlc_jaro_winkler.h`.
//!
//! Upstream provenance:
//! - File: `src/config/vlc_jaro_winkler.h` (paired implementation in `src/config/jaro_winkler.c`)
//! - Upstream VLC license context: LGPL-2.1-or-later / GPL-2.0-or-later;
//!   `vlc_jaro_winkler.h` itself carries the MIT license (Copyright 2015 Danny Guo,
//!   Copyright 2018, 2019 Lyndon Brown), based on the `strsim` crate.
//!
//! This module provides a 100% self-contained, safe pure-Rust implementation of
//! [`vlc_jaro_winkler`], calculating the Jaro-Winkler string similarity metric
//! in `[0.0, 1.0]` without placing a cap on the common prefix length adjusted for.

use crate::prelude::*;

/// Scaling factor applied per common prefix byte in VLC's Jaro-Winkler metric.
pub const VLC_JARO_WINKLER_PREFIX_SCALE: f64 = 0.1;

/// Returns the number of leading bytes shared by `a` and `b`.
#[inline]
fn split_on_common_prefix(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

/// Computes the inner Jaro similarity over byte slices, returning
/// `(jaro_distance, common_prefix_len)`.
///
/// Mirrors `jaro_inner` from upstream `src/config/jaro_winkler.c`.
fn jaro_inner_bytes(a: &[u8], b: &[u8]) -> VlcResult<(f32, usize)> {
    if a.is_empty() ^ b.is_empty() {
        return Ok((0.0, 0));
    }

    let prefix_char_count = split_on_common_prefix(a, b);
    let a_suffix = &a[prefix_char_count..];
    let b_suffix = &b[prefix_char_count..];

    if a_suffix.is_empty() && b_suffix.is_empty() {
        return Ok((1.0, 0));
    }

    let a_numchars = a_suffix.len() + prefix_char_count;
    let b_suffix_len = b_suffix.len();
    let b_numchars = b_suffix_len + prefix_char_count;

    // Prevent unsigned underflow when calculating `search_range` for 1-byte inputs.
    if a_numchars == 1 && b_numchars == 1 {
        return Ok((0.0, prefix_char_count));
    }

    let search_range = (a_numchars.max(b_numchars) / 2) - 1;

    let mut b_consumed = Vec::new();
    b_consumed
        .try_reserve_exact(b_suffix_len)
        .map_err(|_| VlcError::NoMem)?;
    b_consumed.resize(b_suffix_len, false);

    let mut matches = prefix_char_count;
    let mut transpositions: usize = 0;
    let mut b_match_index: usize = 0;

    for (i, &a_byte) in a_suffix.iter().enumerate() {
        let bound_start = i.saturating_sub(search_range);
        let bound_end = b_numchars.min(i.saturating_add(search_range).saturating_add(1));

        if bound_start >= bound_end {
            continue;
        }

        if bound_start > b_suffix_len {
            // Past the end of `b_suffix`.
            break;
        }

        let j_end = bound_end.min(b_suffix_len);
        for j in bound_start..j_end {
            if a_byte == b_suffix[j] && !b_consumed[j] {
                b_consumed[j] = true;
                matches += 1;

                if j < b_match_index {
                    transpositions += 1;
                }
                b_match_index = j;
                break;
            }
        }
    }

    if matches == 0 {
        return Ok((0.0, prefix_char_count));
    }

    let matches_f = matches as f32;
    let a_len_f = a_numchars as f32;
    let b_len_f = b_numchars as f32;
    let transpositions_f = transpositions as f32;

    let jaro = ((1.0_f64 / 3.0_f64)
        * ((matches_f / a_len_f) as f64
            + (matches_f / b_len_f) as f64
            + ((matches_f - transpositions_f) / matches_f) as f64)) as f32;

    Ok((jaro, prefix_char_count))
}

/// Calculate a "Jaro Winkler" metric over raw byte slices.
///
/// Mirrors `vlc_jaro_winkler(const char *a, const char *b, float *res)` from
/// `src/config/vlc_jaro_winkler.h`, returning the similarity score in
/// `[0.0, 1.0]` or `Err(VlcError::NoMem)` on allocation failure.
///
/// Note: Like upstream VLC, this implementation does not place a limit on the
/// common prefix length adjusted for, and clamps the boosted score at `1.0`.
pub fn vlc_jaro_winkler_bytes(a: &[u8], b: &[u8]) -> VlcResult<f32> {
    let (jaro_distance, prefix_char_count) = jaro_inner_bytes(a, b)?;

    let jaro_winkler_distance = (jaro_distance as f64
        + (VLC_JARO_WINKLER_PREFIX_SCALE
            * (prefix_char_count as f32 as f64)
            * (1.0_f64 - jaro_distance as f64))) as f32;

    Ok(if jaro_winkler_distance <= 1.0 {
        jaro_winkler_distance
    } else {
        1.0
    })
}

/// Calculate a "Jaro Winkler" metric between UTF-8 strings `a` and `b`.
///
/// Algorithm: <http://en.wikipedia.org/wiki/Jaro%E2%80%93Winkler_distance>
///
/// Like Jaro similarity, but gives a boost to strings that have a common
/// prefix. This implementation does not place a limit on the common prefix
/// length adjusted for.
///
/// Returns `Ok(score)` in `[0.0, 1.0]`, or `Err(VlcError::NoMem)` on allocation
/// failure.
pub fn vlc_jaro_winkler(a: &str, b: &str) -> VlcResult<f32> {
    vlc_jaro_winkler_bytes(a.as_bytes(), b.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        let diff = (actual - expected).abs();
        assert!(
            diff < 1e-5,
            "expected {expected:.6}, got {actual:.6} (diff {diff:.6})"
        );
    }

    #[test]
    fn empty_and_exact_matches() {
        assert_close(vlc_jaro_winkler("", "").unwrap(), 1.0);
        assert_close(vlc_jaro_winkler("vlc", "vlc").unwrap(), 1.0);
        assert_close(vlc_jaro_winkler("", "vlc").unwrap(), 0.0);
        assert_close(vlc_jaro_winkler("vlc", "").unwrap(), 0.0);
    }

    #[test]
    fn single_char_and_disjoint_strings() {
        assert_close(vlc_jaro_winkler("a", "b").unwrap(), 0.0);
        assert_close(vlc_jaro_winkler("abc", "xyz").unwrap(), 0.0);
        assert_close(vlc_jaro_winkler("a", "ab").unwrap(), 0.85);
    }

    #[test]
    fn classic_jaro_winkler_similarity() {
        // "martha" vs "marhta": prefix=3, jaro=17/18, jw=17.3/18
        assert_close(vlc_jaro_winkler("martha", "marhta").unwrap(), 17.3 / 18.0);
    }

    #[test]
    fn unbounded_common_prefix_and_clamp() {
        // Upstream VLC does not cap prefix length at 4:
        // "abcdefghij" vs "abcdefghji" has prefix=8 -> 0.99333334 (vs 0.98 if capped at 4).
        let score = vlc_jaro_winkler("abcdefghij", "abcdefghji").unwrap();
        assert!(score > 0.99, "expected unbounded prefix boost > 0.99, got {score}");
        assert_close(score, 0.993_333_34);

        // Prefix >= 10 with mismatch in suffix would exceed 1.0 before clamping.
        let clamped = vlc_jaro_winkler("abcdefghijklxy", "abcdefghijklyx").unwrap();
        assert_close(clamped, 1.0);
    }

    #[test]
    fn raw_bytes_similarity() {
        // Length 3 -> search_range = (3 / 2) - 1 = 0, so only the leading 0xff
        // prefix byte matches: jaro = 5/9, jw = 5/9 + 0.1 * 1 * 4/9 = 0.6.
        assert_close(
            vlc_jaro_winkler_bytes(&[0xff, 0x01, 0xfe], &[0xff, 0xfe, 0x01]).unwrap(),
            0.6,
        );
        // Length 4 -> search_range = (4 / 2) - 1 = 1, allowing the swapped tail
        // bytes to match as a transposition: jaro = 11/12, jw = 11.2/12.
        let score =
            vlc_jaro_winkler_bytes(&[0xff, 0xaa, 0x01, 0xfe], &[0xff, 0xaa, 0xfe, 0x01]).unwrap();
        assert!(score > 0.7 && score < 1.0, "unexpected byte score: {score}");
        assert_close(score, 11.2 / 12.0);
    }
}
