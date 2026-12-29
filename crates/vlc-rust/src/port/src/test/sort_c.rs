//! Pure-Rust port of `videolan/vlc` [`src/test/sort.c`](https://code.videolan.org/videolan/vlc/-/blob/master/src/test/sort.c).
//!
//! Ported from `src/test/sort.c` (and the self-contained `vlc_filenamecmp`
//! helper from `src/text/strings.c` so this module compiles standalone).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2017 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//!   as published by the Free Software Foundation; either version 2.1 of the
//!   License, or (at your option) any later version.

use std::cmp::Ordering;

use crate::prelude::*;

/// Upstream VLC test module name (`vlc_module_name[] = "test_sort"`).
pub const VLC_MODULE_NAME: &str = "test_sort";

/// Parses a leading base-10 unsigned integer from `bytes`, saturating at
/// `u64::MAX` on overflow (mirroring `strtoull(..., NULL, 10)` clamping).
fn parse_u64_prefix(bytes: &[u8]) -> u64 {
    let mut acc: u64 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            break;
        }
        let digit = (b - b'0') as u64;
        acc = acc.saturating_mul(10).saturating_add(digit);
    }
    acc
}

/// Natural filename comparison matching `vlc_filenamecmp(const char *, const char *)`.
///
/// Finds the first differing byte position; if both characters at that position
/// are ASCII digits (`'0'..='9'`), compares the unsigned decimal numbers
/// starting at that position. If the numeric values are equal (e.g. leading
/// zeroes such as `"foo01.ogg"` vs `"foo1.ogg"`, or both overflow `u64::MAX`),
/// or if either differing byte is non-digit, falls back to lexicographical
/// comparison (`a.cmp(b)`).
pub fn vlc_filenamecmp_ord(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let common = ab.iter().zip(bb.iter()).take_while(|(x, y)| x == y).count();

    if common == ab.len() && common == bb.len() {
        return Ordering::Equal;
    }

    let ca_is_digit = matches!(ab.get(common), Some(b'0'..=b'9'));
    let cb_is_digit = matches!(bb.get(common), Some(b'0'..=b'9'));

    if !ca_is_digit || !cb_is_digit {
        return a.cmp(b);
    }

    let ua = parse_u64_prefix(&ab[common..]);
    let ub = parse_u64_prefix(&bb[common..]);

    if ua == ub {
        a.cmp(b)
    } else {
        ua.cmp(&ub)
    }
}

/// C-style integer comparator matching `int vlc_filenamecmp(const char *, const char *)`.
///
/// Returns `-1` when `a < b`, `0` when `a == b`, and `+1` when `a > b`.
pub fn vlc_filenamecmp(a: &str, b: &str) -> i32 {
    match vlc_filenamecmp_ord(a, b) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Asserts that `cmp(small, big) < 0`, mirroring `test_smaller` in `src/test/sort.c`.
///
/// Returns `Err(VlcError::Generic(_))` instead of terminating the process on failure.
pub fn test_smaller<F>(small: &str, big: &str, cmp: F) -> VlcResult<()>
where
    F: Fn(&str, &str) -> i32,
{
    let ret = cmp(small, big);
    if ret >= 0 {
        let rel = if ret != 0 { ">" } else { "==" };
        return Err(VlcError::Generic(format!(
            "Failure: \"{small}\" {rel} \"{big}\""
        )));
    }
    Ok(())
}

/// Asserts that `cmp(s, s) == 0`, mirroring `test_equal` in `src/test/sort.c`.
///
/// Returns `Err(VlcError::Generic(_))` instead of terminating the process on failure.
pub fn test_equal<F>(s: &str, cmp: F) -> VlcResult<()>
where
    F: Fn(&str, &str) -> i32,
{
    let ret = cmp(s, s);
    if ret != 0 {
        let rel = if ret < 0 { "<" } else { ">" };
        return Err(VlcError::Generic(format!("Failure: \"{s}\" {rel} \"{s}\"")));
    }
    Ok(())
}

/// Runs the complete upstream `main()` test suite from `src/test/sort.c`.
pub fn run_sort_tests() -> VlcResult<()> {
    test_smaller("", "a", vlc_filenamecmp)?;
    test_smaller("a", "b", vlc_filenamecmp)?;
    test_smaller("foo1.ogg", "foo2.ogg", vlc_filenamecmp)?;
    test_smaller("foo2.ogg", "foo10.ogg", vlc_filenamecmp)?;
    test_smaller("foo1.ogg", "foo10.ogg", vlc_filenamecmp)?;
    test_smaller("foo01.ogg", "foo1.ogg", vlc_filenamecmp)?;
    test_equal("", vlc_filenamecmp)?;
    test_equal("a", vlc_filenamecmp)?;
    test_equal("123", vlc_filenamecmp)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_sort_suite_passes() {
        assert_eq!(VLC_MODULE_NAME, "test_sort");
        assert_eq!(run_sort_tests(), Ok(()));
    }

    #[test]
    fn natural_numeric_and_leading_zero_ordering() {
        assert_eq!(vlc_filenamecmp("track2.flac", "track10.flac"), -1);
        assert_eq!(vlc_filenamecmp("track10.flac", "track2.flac"), 1);
        assert_eq!(vlc_filenamecmp("foo01.ogg", "foo1.ogg"), -1);
        assert_eq!(vlc_filenamecmp("foo1.ogg", "foo01.ogg"), 1);
        assert_eq!(vlc_filenamecmp_ord("ep9", "ep10"), Ordering::Less);
    }

    #[test]
    fn overflow_and_non_digit_fallback_edges() {
        // Both exceed u64::MAX, so parse_u64_prefix saturates and falls back to lexical order.
        let big_a = "file999999999999999999999991.mkv";
        let big_b = "file999999999999999999999992.mkv";
        assert_eq!(vlc_filenamecmp(big_a, big_b), -1);
        assert_eq!(vlc_filenamecmp(big_b, big_a), 1);
        assert_eq!(vlc_filenamecmp("abc", "abc"), 0);
        assert_eq!(vlc_filenamecmp("", ""), 0);
    }

    #[test]
    fn comparator_helpers_report_failures_without_exiting() {
        let smaller_err = test_smaller("b", "a", vlc_filenamecmp).unwrap_err();
        assert_eq!(
            smaller_err,
            VlcError::Generic("Failure: \"b\" > \"a\"".to_string())
        );

        let equal_err = test_equal("x", |_, _| -1).unwrap_err();
        assert_eq!(
            equal_err,
            VlcError::Generic("Failure: \"x\" < \"x\"".to_string())
        );
    }
}
