//! Pure-Rust port of `videolan/vlc` `src/test/jaro_winkler.c`.
//!
//! Upstream file: `src/test/jaro_winkler.c` (~101 LOC)
//! Upstream copyright:
//! - Copyright 2015 Danny Guo
//! - Copyright 2018 Lyndon Brown
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream VLC test module identifier (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_jarowinkler";

/// Comparison mode corresponding to `test1` (exact) and `test2` (within tolerance).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Tolerance {
    /// Exact floating-point equality (`actual == expected`, as in `test1`).
    Exact,
    /// Absolute difference strictly less than `accuracy` (`|expected - actual| < accuracy`, as in `test2`).
    Within(f32),
}

/// Declarative representation of a single upstream test vector.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct JaroWinklerTestCase {
    pub name: &'static str,
    pub expected: f32,
    pub a: &'static str,
    pub b: &'static str,
    pub tolerance: Tolerance,
}

/// Outcome of evaluating a single [`JaroWinklerTestCase`].
#[derive(Debug, Clone, PartialEq)]
pub struct JaroWinklerCaseResult {
    pub name: &'static str,
    pub expected: f32,
    pub actual: f32,
    pub tolerance: Tolerance,
    pub a: &'static str,
    pub b: &'static str,
    pub passed: bool,
}

impl JaroWinklerCaseResult {
    /// Formats a status line matching upstream `printf("[TEST] ...")`.
    pub fn format_log_line(&self) -> String {
        let status = if self.passed { "pass" } else { "FAIL" };
        match self.tolerance {
            Tolerance::Exact => format!(
                "[TEST] expected: {:.6}, actual: {:.6}, accuracy: n/a, result: {}, (a: {}), (b: {})",
                self.expected, self.actual, status, self.a, self.b
            ),
            Tolerance::Within(acc) => format!(
                "[TEST] expected: {:.6}, actual: {:.6}, accuracy: {:.6}, result: {}, (a: {}), (b: {})",
                self.expected, self.actual, acc, status, self.a, self.b
            ),
        }
    }
}

/// Counts leading matching bytes between `a` and `b` (`split_on_common_prefix`).
fn split_on_common_prefix(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

/// Inner Jaro similarity metric returning `(common_prefix_len, jaro_score)`.
fn jaro_inner(a: &[u8], b: &[u8]) -> (usize, f32) {
    if a.is_empty() ^ b.is_empty() {
        return (0, 0.0);
    }

    let prefix_char_count = split_on_common_prefix(a, b);
    let a_suffix = &a[prefix_char_count..];
    let b_suffix = &b[prefix_char_count..];

    if a_suffix.is_empty() && b_suffix.is_empty() {
        return (0, 1.0);
    }

    let a_numchars = a_suffix.len() + prefix_char_count;
    let b_suffix_len = b_suffix.len();
    let b_numchars = b_suffix_len + prefix_char_count;

    // Prevent underflow/overflow when computing the search range for single-byte inputs.
    if a_numchars == 1 && b_numchars == 1 {
        return (prefix_char_count, 0.0);
    }

    let search_range = (a_numchars.max(b_numchars) / 2).saturating_sub(1);
    let mut b_consumed = vec![false; b_numchars];

    let mut matches: usize = prefix_char_count;
    let mut transpositions: usize = 0;
    let mut b_match_index: usize = 0;

    for (i, &a_byte) in a_suffix.iter().enumerate() {
        let bound_start = i.saturating_sub(search_range);
        let bound_end = b_numchars.min(i + search_range + 1);

        if bound_start >= bound_end {
            continue;
        }
        if bound_start > b_suffix_len {
            break;
        }

        let scan_end = bound_end.min(b_suffix_len);
        for j in bound_start..scan_end {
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
        return (prefix_char_count, 0.0);
    }

    let m = matches as f32;
    let t = transpositions as f32;
    let jaro = (1.0_f64 / 3.0_f64)
        * f64::from((m / a_numchars as f32) + (m / b_numchars as f32) + ((m - t) / m));

    (prefix_char_count, jaro as f32)
}

/// Calculates the Jaro-Winkler similarity score over raw byte slices (`[0.0, 1.0]`).
///
/// Mirrors `vlc_jaro_winkler(const char *a, const char *b, float *res)` from
/// `src/config/jaro_winkler.c` with no cap on the common prefix length.
pub fn vlc_jaro_winkler_bytes(a: &[u8], b: &[u8]) -> f32 {
    let (prefix_char_count, jaro_distance) = jaro_inner(a, b);
    let jaro_winkler_distance = (f64::from(jaro_distance)
        + (0.1_f64 * f64::from(prefix_char_count as f32) * (1.0_f64 - f64::from(jaro_distance))))
        as f32;

    if jaro_winkler_distance <= 1.0 {
        jaro_winkler_distance
    } else {
        1.0
    }
}

/// Calculates the Jaro-Winkler similarity score for two strings (`vlc_jaro_winkler`).
pub fn vlc_jaro_winkler(a: &str, b: &str) -> VlcResult<f32> {
    Ok(vlc_jaro_winkler_bytes(a.as_bytes(), b.as_bytes()))
}

/// Evaluates an exact-match test assertion (upstream `test1`).
pub fn check_exact(name: &'static str, expected: f32, a: &'static str, b: &'static str) -> JaroWinklerCaseResult {
    let actual = vlc_jaro_winkler_bytes(a.as_bytes(), b.as_bytes());
    let passed = actual == expected;
    JaroWinklerCaseResult {
        name,
        expected,
        actual,
        tolerance: Tolerance::Exact,
        a,
        b,
        passed,
    }
}

/// Evaluates an approximate-match test assertion (upstream `test2`).
pub fn check_approx(
    name: &'static str,
    expected: f32,
    a: &'static str,
    b: &'static str,
    accuracy: f32,
) -> JaroWinklerCaseResult {
    let actual = vlc_jaro_winkler_bytes(a.as_bytes(), b.as_bytes());
    let passed = (expected - actual).abs() < accuracy;
    JaroWinklerCaseResult {
        name,
        expected,
        actual,
        tolerance: Tolerance::Within(accuracy),
        a,
        b,
        passed,
    }
}

/// Returns the complete suite of 15 test cases defined in `src/test/jaro_winkler.c`.
pub const fn upstream_test_cases() -> &'static [JaroWinklerTestCase] {
    &[
        JaroWinklerTestCase {
            name: "both_empty",
            expected: 1.0,
            a: "",
            b: "",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "first_empty",
            expected: 0.0,
            a: "",
            b: "jaro-winkler",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "second_empty",
            expected: 0.0,
            a: "distance",
            b: "",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "same",
            expected: 1.0,
            a: "Jaro-Winkler",
            b: "Jaro-Winkler",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "diff_short_1",
            expected: 0.813,
            a: "dixon",
            b: "dicksonx",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "diff_short_2",
            expected: 0.813,
            a: "dicksonx",
            b: "dixon",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "same_one_character",
            expected: 1.0,
            a: "a",
            b: "a",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "diff_one_character",
            expected: 0.0,
            a: "a",
            b: "b",
            tolerance: Tolerance::Exact,
        },
        JaroWinklerTestCase {
            name: "diff_no_transposition",
            expected: 0.840,
            a: "dwayne",
            b: "duane",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "diff_with_transposition",
            expected: 0.961,
            a: "martha",
            b: "marhta",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "names",
            expected: 0.562,
            a: "Friedrich Nietzsche",
            b: "Fran-Paul Sartre",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "long_prefix",
            expected: 0.911,
            a: "cheeseburger",
            b: "cheese fries",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "more_names",
            expected: 0.868,
            a: "Thorkel",
            b: "Thorgier",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "length_of_one",
            expected: 0.738,
            a: "Dinsdale",
            b: "D",
            tolerance: Tolerance::Within(0.001),
        },
        JaroWinklerTestCase {
            name: "very_long_prefix",
            expected: 1.0,
            a: "thequickbrownfoxjumpedoverx",
            b: "thequickbrownfoxjumpedovery",
            tolerance: Tolerance::Within(0.001),
        },
    ]
}

/// Runs all 15 upstream test cases and returns `(has_problems, results)`.
pub fn run_all_cases() -> (bool, Vec<JaroWinklerCaseResult>) {
    let mut problems = false;
    let mut results = Vec::with_capacity(upstream_test_cases().len());

    for case in upstream_test_cases() {
        let res = match case.tolerance {
            Tolerance::Exact => check_exact(case.name, case.expected, case.a, case.b),
            Tolerance::Within(acc) => check_approx(case.name, case.expected, case.a, case.b, acc),
        };
        if !res.passed {
            problems = true;
        }
        results.push(res);
    }

    (problems, results)
}

/// Ported entry point corresponding to `int main(void)` in `src/test/jaro_winkler.c`.
/// Returns `0` when all cases pass, or `-1` on failure.
pub fn run_main() -> i32 {
    let (problems, _results) = run_all_cases();
    if problems { -1 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_boundary_cases() {
        assert!(check_exact("both_empty", 1.0, "", "").passed);
        assert!(check_exact("first_empty", 0.0, "", "jaro-winkler").passed);
        assert!(check_exact("second_empty", 0.0, "distance", "").passed);
        assert!(check_exact("same", 1.0, "Jaro-Winkler", "Jaro-Winkler").passed);
        assert!(check_exact("same_one_character", 1.0, "a", "a").passed);
        assert!(check_exact("diff_one_character", 0.0, "a", "b").passed);
    }

    #[test]
    fn test_approximate_similarity_cases() {
        assert!(check_approx("diff_short_1", 0.813, "dixon", "dicksonx", 0.001).passed);
        assert!(check_approx("diff_short_2", 0.813, "dicksonx", "dixon", 0.001).passed);
        assert!(check_approx("diff_no_transposition", 0.840, "dwayne", "duane", 0.001).passed);
        assert!(check_approx("diff_with_transposition", 0.961, "martha", "marhta", 0.001).passed);
        assert!(check_approx("names", 0.562, "Friedrich Nietzsche", "Fran-Paul Sartre", 0.001).passed);
        assert!(check_approx("long_prefix", 0.911, "cheeseburger", "cheese fries", 0.001).passed);
        assert!(check_approx("more_names", 0.868, "Thorkel", "Thorgier", 0.001).passed);
        assert!(check_approx("length_of_one", 0.738, "Dinsdale", "D", 0.001).passed);
        assert!(
            check_approx(
                "very_long_prefix",
                1.0,
                "thequickbrownfoxjumpedoverx",
                "thequickbrownfoxjumpedovery",
                0.001
            )
            .passed
        );
    }

    #[test]
    fn test_run_main_and_all_upstream_cases() {
        let (problems, results) = run_all_cases();
        assert!(!problems);
        assert_eq!(results.len(), 15);
        assert!(results.iter().all(|r| r.passed));
        assert_eq!(run_main(), 0);
    }

    #[test]
    fn test_module_metadata_and_log_formatting() {
        assert_eq!(VLC_MODULE_NAME, "test_jarowinkler");
        let res = check_exact("same", 1.0, "abc", "abc");
        let log = res.format_log_line();
        assert!(log.contains("result: pass"));
        assert!(log.contains("accuracy: n/a"));

        let approx = check_approx("dwayne", 0.840, "dwayne", "duane", 0.001);
        let approx_log = approx.format_log_line();
        assert!(approx_log.contains("result: pass"));
        assert!(approx_log.contains("accuracy: 0.001000"));
    }

    #[test]
    fn test_symmetry_and_clamping() {
        let ab = vlc_jaro_winkler("dixon", "dicksonx").unwrap();
        let ba = vlc_jaro_winkler("dicksonx", "dixon").unwrap();
        assert!((ab - ba).abs() < 1e-6);

        let clamped = vlc_jaro_winkler(
            "thequickbrownfoxjumpedoverx",
            "thequickbrownfoxjumpedovery",
        )
        .unwrap();
        assert!((0.0..=1.0).contains(&clamped));
        assert_eq!(clamped, 1.0);
    }
}
