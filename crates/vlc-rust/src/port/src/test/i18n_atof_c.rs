//! Pure-Rust port of `videolan/vlc` [`src/test/i18n_atof.c`].
//!
//! Upstream source: `src/test/i18n_atof.c` (Copyright (C) 2006 Rémi Denis-Courmont).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Tests C-locale floating-point parsing (`vlc_atof_c` and `vlc_strtod_c`) to
//! verify that `'.'` is always accepted as the decimal point and non-C locale
//! separators such as `','` or `'#'` stop parsing cleanly.

use crate::prelude::*;

/// Returns `true` if `b` is whitespace in the POSIX `"C"` locale.
const fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Converts an ASCII hexadecimal digit byte to its numeric value `0..=15`.
const fn hex_digit_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses a C-locale hexadecimal floating-point prefix (`0x[hexdigits][.hexdigits][p[+-]digits]`).
fn parse_hex_float(sign: f64, s: &str) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    if b.len() < 2 || b[0] != b'0' || !matches!(b[1], b'x' | b'X') {
        return None;
    }

    let mut pos = 2;
    let mut mantissa: u64 = 0;
    let mut sig_digits = 0usize;
    let mut int_hex_digits = 0usize;
    let mut extra_int_bits: i32 = 0;

    while pos < b.len() {
        let Some(d) = hex_digit_val(b[pos]) else {
            break;
        };
        int_hex_digits += 1;
        if sig_digits < 15 {
            mantissa = (mantissa << 4) | (d as u64);
            if mantissa != 0 {
                sig_digits += 1;
            }
        } else {
            extra_int_bits = extra_int_bits.saturating_add(4);
        }
        pos += 1;
    }

    let mut frac_hex_digits = 0usize;
    let mut frac_bits_used: i32 = 0;
    if pos < b.len() && b[pos] == b'.' {
        pos += 1;
        while pos < b.len() {
            let Some(d) = hex_digit_val(b[pos]) else {
                break;
            };
            frac_hex_digits += 1;
            if sig_digits < 15 {
                mantissa = (mantissa << 4) | (d as u64);
                if mantissa != 0 {
                    sig_digits += 1;
                }
                frac_bits_used = frac_bits_used.saturating_add(4);
            }
            pos += 1;
        }
    }

    if int_hex_digits == 0 && frac_hex_digits == 0 {
        return None;
    }

    let mut bin_exp: i32 = 0;
    if pos < b.len() && matches!(b[pos], b'p' | b'P') {
        let mut exp_pos = pos + 1;
        let exp_sign = if exp_pos < b.len() && b[exp_pos] == b'-' {
            exp_pos += 1;
            -1i32
        } else if exp_pos < b.len() && b[exp_pos] == b'+' {
            exp_pos += 1;
            1i32
        } else {
            1i32
        };

        let digit_start = exp_pos;
        let mut exp_val: i32 = 0;
        while exp_pos < b.len() && b[exp_pos].is_ascii_digit() {
            exp_val = exp_val
                .saturating_mul(10)
                .saturating_add((b[exp_pos] - b'0') as i32);
            exp_pos += 1;
        }
        if exp_pos > digit_start {
            bin_exp = exp_sign.saturating_mul(exp_val);
            pos = exp_pos;
        }
    }

    if mantissa == 0 {
        return Some((sign * 0.0, pos));
    }

    let total_exp = bin_exp
        .saturating_add(extra_int_bits)
        .saturating_sub(frac_bits_used);
    let value = sign * (mantissa as f64) * 2.0_f64.powi(total_exp);
    Some((value, pos))
}

/// Parses a double-precision float in the POSIX `"C"` locale (`vlc_strtod_c`).
///
/// Returns `(value, remainder)` where `remainder` starts at the first unparsed
/// byte of `input` (matching `*end` in C). If no valid floating-point prefix
/// can be parsed, returns `(0.0, input)`.
pub fn vlc_strtod_c(input: &str) -> (f64, &str) {
    let bytes = input.as_bytes();
    let mut ws_end = 0;

    while ws_end < bytes.len() && is_c_space(bytes[ws_end]) {
        ws_end += 1;
    }
    if ws_end == bytes.len() {
        return (0.0, input);
    }

    let mut i = ws_end;
    let sign = match bytes[i] {
        b'+' => {
            i += 1;
            1.0_f64
        }
        b'-' => {
            i += 1;
            -1.0_f64
        }
        _ => 1.0_f64,
    };

    let after_sign = &input[i..];

    // Case-insensitive INF / INFINITY.
    if after_sign.len() >= 3 && after_sign[..3].eq_ignore_ascii_case("inf") {
        let consumed = if after_sign.len() >= 8 && after_sign[..8].eq_ignore_ascii_case("infinity") {
            8
        } else {
            3
        };
        return (sign * f64::INFINITY, &after_sign[consumed..]);
    }

    // Case-insensitive NAN[(n-char-sequence)].
    if after_sign.len() >= 3 && after_sign[..3].eq_ignore_ascii_case("nan") {
        let mut consumed = 3;
        let rem_bytes = after_sign.as_bytes();
        if consumed < rem_bytes.len() && rem_bytes[consumed] == b'(' {
            let mut j = consumed + 1;
            while j < rem_bytes.len()
                && (rem_bytes[j].is_ascii_alphanumeric() || rem_bytes[j] == b'_')
            {
                j += 1;
            }
            if j < rem_bytes.len() && rem_bytes[j] == b')' {
                consumed = j + 1;
            }
        }
        let nan = if sign.is_sign_negative() {
            -f64::NAN
        } else {
            f64::NAN
        };
        return (nan, &after_sign[consumed..]);
    }

    // Hexadecimal floating-point literal (0x... / 0X...).
    if after_sign.len() >= 2
        && after_sign.as_bytes()[0] == b'0'
        && matches!(after_sign.as_bytes()[1], b'x' | b'X')
    {
        if let Some((val, consumed)) = parse_hex_float(sign, after_sign) {
            return (val, &after_sign[consumed..]);
        }
    }

    // Decimal floating-point literal: [digits][.digits][e/E[+-]digits].
    let dec_bytes = after_sign.as_bytes();
    let mut pos = 0;
    let mut int_digits = 0usize;
    while pos < dec_bytes.len() && dec_bytes[pos].is_ascii_digit() {
        pos += 1;
        int_digits += 1;
    }

    let mut frac_digits = 0usize;
    if pos < dec_bytes.len() && dec_bytes[pos] == b'.' {
        pos += 1;
        while pos < dec_bytes.len() && dec_bytes[pos].is_ascii_digit() {
            pos += 1;
            frac_digits += 1;
        }
    }

    if int_digits == 0 && frac_digits == 0 {
        return (0.0, input);
    }

    if pos < dec_bytes.len() && matches!(dec_bytes[pos], b'e' | b'E') {
        let mut exp_pos = pos + 1;
        if exp_pos < dec_bytes.len() && matches!(dec_bytes[exp_pos], b'+' | b'-') {
            exp_pos += 1;
        }
        let exp_digit_start = exp_pos;
        while exp_pos < dec_bytes.len() && dec_bytes[exp_pos].is_ascii_digit() {
            exp_pos += 1;
        }
        if exp_pos > exp_digit_start {
            pos = exp_pos;
        }
    }

    let num_slice = &input[ws_end..i + pos];
    match num_slice.parse::<f64>() {
        Ok(val) => (val, &after_sign[pos..]),
        Err(_) => (0.0, input),
    }
}

/// Parses a double-precision float in the POSIX `"C"` locale (`vlc_atof_c`).
///
/// Equivalent to `vlc_strtod_c(input).0`.
pub fn vlc_atof_c(input: &str) -> f64 {
    vlc_strtod_c(input).0
}

/// Runs the upstream `src/test/i18n_atof.c` assertion suite.
pub fn run_i18n_atof_test() -> VlcResult<()> {
    let dot9 = "999999.999999";
    let comma9 = "999999,999999";
    let sharp9 = "999999#999999";

    let check = |cond: bool, msg: &str| -> VlcResult<()> {
        if cond {
            Ok(())
        } else {
            Err(VlcError::Generic(msg.to_string()))
        }
    };

    check(vlc_atof_c("0") == 0.0, "vlc_atof_c(\"0\") != 0.0")?;
    check(vlc_atof_c("1") == 1.0, "vlc_atof_c(\"1\") != 1.0")?;
    check(vlc_atof_c("1.") == 1.0, "vlc_atof_c(\"1.\") != 1.0")?;
    check(vlc_atof_c("1,") == 1.0, "vlc_atof_c(\"1,\") != 1.0")?;
    check(vlc_atof_c("1#") == 1.0, "vlc_atof_c(\"1#\") != 1.0")?;
    check(
        vlc_atof_c(dot9) == 999_999.999_999,
        "vlc_atof_c(dot9) != 999999.999999",
    )?;
    check(vlc_atof_c(comma9) == 999_999.0, "vlc_atof_c(comma9) != 999999.0")?;
    check(vlc_atof_c(sharp9) == 999_999.0, "vlc_atof_c(sharp9) != 999999.0")?;
    check(vlc_atof_c("invalid") == 0.0, "vlc_atof_c(\"invalid\") != 0.0")?;

    let (val_dot, end_dot) = vlc_strtod_c(dot9);
    check(
        val_dot == 999_999.999_999 && end_dot.is_empty(),
        "vlc_strtod_c(dot9) mismatch",
    )?;

    let (val_comma, end_comma) = vlc_strtod_c(comma9);
    check(
        val_comma == 999_999.0 && end_comma.starts_with(','),
        "vlc_strtod_c(comma9) mismatch",
    )?;

    let (val_sharp, end_sharp) = vlc_strtod_c(sharp9);
    check(
        val_sharp == 999_999.0 && end_sharp.starts_with('#'),
        "vlc_strtod_c(sharp9) mismatch",
    )?;

    Ok(())
}

/// Entry point mirroring `int main(void)` in `src/test/i18n_atof.c`.
pub fn main() -> i32 {
    assert!(run_i18n_atof_test().is_ok());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_i18n_atof_suite_passes() {
        assert_eq!(run_i18n_atof_test(), Ok(()));
        assert_eq!(main(), 0);
    }

    #[test]
    fn atof_c_basic_and_non_c_separators() {
        assert_eq!(vlc_atof_c("0"), 0.0);
        assert_eq!(vlc_atof_c("1"), 1.0);
        assert_eq!(vlc_atof_c("1."), 1.0);
        assert_eq!(vlc_atof_c("1,"), 1.0);
        assert_eq!(vlc_atof_c("1#"), 1.0);
        assert_eq!(vlc_atof_c("999999.999999"), 999_999.999_999);
        assert_eq!(vlc_atof_c("999999,999999"), 999_999.0);
        assert_eq!(vlc_atof_c("999999#999999"), 999_999.0);
        assert_eq!(vlc_atof_c("invalid"), 0.0);
    }

    #[test]
    fn strtod_c_end_pointers_and_exponents() {
        let (v1, rem1) = vlc_strtod_c("999999.999999");
        assert_eq!(v1, 999_999.999_999);
        assert_eq!(rem1, "");

        let (v2, rem2) = vlc_strtod_c("999999,999999");
        assert_eq!(v2, 999_999.0);
        assert!(rem2.starts_with(','));

        let (v3, rem3) = vlc_strtod_c("999999#999999");
        assert_eq!(v3, 999_999.0);
        assert!(rem3.starts_with('#'));

        assert_eq!(vlc_strtod_c("  -1.5e2px"), (-150.0, "px"));
        assert_eq!(vlc_strtod_c("1e"), (1.0, "e"));
        assert_eq!(vlc_strtod_c(".5"), (0.5, ""));
        assert_eq!(vlc_strtod_c("."), (0.0, "."));
    }

    #[test]
    fn strtod_c_special_values_and_hex_floats() {
        assert_eq!(vlc_strtod_c("inf"), (f64::INFINITY, ""));
        assert_eq!(vlc_strtod_c("-Infinity!"), (f64::NEG_INFINITY, "!"));

        let (nan_val, nan_rem) = vlc_strtod_c("NaN(abc)tail");
        assert!(nan_val.is_nan());
        assert_eq!(nan_rem, "tail");

        assert_eq!(vlc_strtod_c("0x1.8p1"), (3.0, ""));
        assert_eq!(vlc_strtod_c("-0x10p-2rest"), (-4.0, "rest"));
        assert_eq!(vlc_strtod_c("0xz"), (0.0, "xz"));
    }
}
