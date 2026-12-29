//! Pure-Rust port of `videolan/vlc` `src/config/jaro_winkler.c`
//! (and its public declaration in `src/config/vlc_jaro_winkler.h`).
//!
//! Upstream provenance:
//! - File: `src/config/jaro_winkler.c` in `videolan/vlc`
//! - Upstream authors & license: Copyright 2015 Danny Guo, Copyright 2018-2019 Lyndon Brown,
//!   originally adapted from `strsim-rs` under the MIT license within the VLC codebase
//!   (LGPL-2.1-or-later / GPL-2.0-or-later project provenance).

use crate::prelude::{VlcError, VlcResult};

/// Checks both byte slices for a common prefix, returning the number of matching bytes.
#[inline]
fn split_on_common_prefix(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

/// Inner Jaro similarity algorithm, also returning the common prefix length
/// for efficiency in the Jaro-Winkler calculation.
#[inline]
fn jaro_inner(a: &[u8], b: &[u8]) -> VlcResult<(usize, f32)> {
    if a.is_empty() ^ b.is_empty() {
        return Ok((0, 0.0));
    }

    let prefix_char_count = split_on_common_prefix(a, b);
    let a_suffix = &a[prefix_char_count..];
    let b_suffix = &b[prefix_char_count..];

    if a_suffix.is_empty() && b_suffix.is_empty() {
        return Ok((0, 1.0));
    }

    let a_numchars = a_suffix.len() + prefix_char_count;
    let b_suffix_len = b_suffix.len();
    let b_numchars = b_suffix_len + prefix_char_count;

    // Prevent underflow when calculating the search range for single-byte strings.
    if a_numchars == 1 && b_numchars == 1 {
        return Ok((prefix_char_count, 0.0));
    }

    let search_range = (a_numchars.max(b_numchars) / 2) - 1;

    if a_numchars > i32::MAX as usize || search_range > i32::MAX as usize {
        return Err(VlcError::InvalidArg(
            "input length exceeds INT_MAX limit".to_owned(),
        ));
    }

    let mut b_consumed = Vec::new();
    b_consumed
        .try_reserve_exact(b_numchars)
        .map_err(|_| VlcError::NoMem)?;
    b_consumed.resize(b_numchars, false);

    let mut matches: usize = prefix_char_count;
    let mut transpositions: usize = 0;
    let mut b_match_index: usize = 0;

    for (i, &a_byte) in a_suffix.iter().enumerate() {
        let bound_start = i.saturating_sub(search_range);
        let bound_end = i.saturating_add(search_range).saturating_add(1).min(b_numchars);

        if bound_start >= bound_end {
            continue;
        }

        if bound_start > b_suffix_len {
            break;
        }

        let inner_end = bound_end.min(b_suffix_len);
        for (j, &b_byte) in b_suffix[bound_start..inner_end].iter().enumerate() {
            let j_idx = bound_start + j;
            if a_byte == b_byte && !b_consumed[j_idx] {
                b_consumed[j_idx] = true;
                matches += 1;

                if j_idx < b_match_index {
                    transpositions += 1;
                }
                b_match_index = j_idx;
                break;
            }
        }
    }

    if matches == 0 {
        return Ok((prefix_char_count, 0.0));
    }

    let matches_f = matches as f32;
    let a_num_f = a_numchars as f32;
    let b_num_f = b_numchars as f32;
    let trans_f = transpositions as f32;

    let jaro = (1.0_f64 / 3.0_f64)
        * ((matches_f / a_num_f) + (matches_f / b_num_f) + ((matches_f - trans_f) / matches_f))
            as f64;

    Ok((prefix_char_count, jaro as f32))
}

/// Calculate the Jaro-Winkler similarity metric over raw byte slices (`[0.0, 1.0]`).
///
/// Mirrors `vlc_jaro_winkler(const char *a, const char *b, float *res)` from
/// `src/config/jaro_winkler.c`, without capping the common prefix length.
pub fn vlc_jaro_winkler_bytes(a: &[u8], b: &[u8]) -> VlcResult<f32> {
    let (prefix_char_count, jaro_distance) = jaro_inner(a, b)?;
    let jaro_d = jaro_distance as f64;
    let jaro_winkler_distance =
        (jaro_d + (0.1_f64 * (prefix_char_count as f32 as f64) * (1.0_f64 - jaro_d))) as f32;

    Ok(if jaro_winkler_distance <= 1.0 {
        jaro_winkler_distance
    } else {
        1.0
    })
}

/// Calculate the Jaro-Winkler similarity metric for two UTF-8 strings (`[0.0, 1.0]`).
///
/// Mirrors `vlc_jaro_winkler(const char *a, const char *b, float *res)` from
/// `src/config/jaro_winkler.c`, operating on UTF-8 bytes identically to C `char *`
/// and without placing a limit on the common prefix length adjusted for.
pub fn vlc_jaro_winkler(a: &str, b: &str) -> VlcResult<f32> {
    vlc_jaro_winkler_bytes(a.as_bytes(), b.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        let diff = (actual - expected).abs();
        assert!(
            diff < 1e-6,
            "expected {expected} (+/- 1e-6), got {actual} (diff={diff})"
        );
    }

    #[test]
    fn identical_and_empty_strings() {
        assert_close(vlc_jaro_winkler("", "").unwrap(), 1.0);
        assert_close(vlc_jaro_winkler("vlc", "vlc").unwrap(), 1.0);
        assert_close(vlc_jaro_winkler("", "vlc").unwrap(), 0.0);
        assert_close(vlc_jaro_winkler("vlc", "").unwrap(), 0.0);
    }

    #[test]
    fn single_char_and_disjoint_strings() {
        assert_close(vlc_jaro_winkler("a", "a").unwrap(), 1.0);
        assert_close(vlc_jaro_winkler("a", "b").unwrap(), 0.0);
        assert_close(vlc_jaro_winkler("abc", "xyz").unwrap(), 0.0);
    }

    #[test]
    fn classic_jaro_winkler_cases() {
        // Matches src/config/jaro_winkler.c exact formula:
        // "martha" vs "marhta": prefix=3, matches=6, transpositions=1 -> Jaro=17/18, JW=0.9611111
        assert_close(vlc_jaro_winkler("martha", "marhta").unwrap(), 0.9611111);
        // "dwayne" vs "duane": prefix=1, matches=4, transpositions=0 -> Jaro=0.8222222, JW=0.84
        assert_close(vlc_jaro_winkler("dwayne", "duane").unwrap(), 0.84);
    }

    #[test]
    fn uncapped_prefix_boost_and_clamp_to_one() {
        // Upstream note: no limit on common prefix length, clamped at 1.0.
        let score = vlc_jaro_winkler("abcdefghijklm", "abcdefghijkln").unwrap();
        assert_close(score, 1.0);

        let un_clamped = vlc_jaro_winkler("abcdefghij", "abcdefghik").unwrap();
        assert_close(un_clamped, 0.99333334);
    }

    #[test]
    fn search_range_zero_and_bytes_api() {
        // Length 2 vs 1 -> search_range = (2/2)-1 = 0; only index 0 can match.
        assert_close(vlc_jaro_winkler("ab", "b").unwrap(), 0.0);
        // "ab" vs "ba": search_range = (2/2)-1 = 0 -> no matches within range 0.
        assert_close(vlc_jaro_winkler("ab", "ba").unwrap(), 0.0);
        // Byte slice API matches string API.
        assert_close(
            vlc_jaro_winkler_bytes(b"dixon", b"dicksonx").unwrap(),
            vlc_jaro_winkler("dixon", "dicksonx").unwrap(),
        );
    }
}
