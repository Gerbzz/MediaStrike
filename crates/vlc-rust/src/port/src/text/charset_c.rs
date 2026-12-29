//! Pure-Rust port of `videolan/vlc` `src/text/charset.c`.
//!
//! Locale-independent ("C" / POSIX numeric locale) string parsing, formatting,
//! stream output, and scanning helpers.
//!
//! Upstream source: `videolan/vlc` `src/text/charset.c` (and `include/vlc_charset.h`).
//! Original copyright (C) 2003-2008 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::fmt::Write as _;
use std::io::Write;

use crate::prelude::*;

/// Returns `true` for ASCII whitespace recognized in the C locale (`" \t\n\r\x0b\x0c"`).
#[inline]
const fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

#[inline]
const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum FloatToken<'a> {
    Inf { negative: bool },
    Nan { negative: bool },
    Decimal(&'a str),
    Hex { negative: bool, mantissa_53: u64, exp2: i64 },
}

/// Scans a C-locale floating-point prefix (`strtod`/`strtof` grammar).
/// Returns `(token, end_byte_offset)` or `None` when no valid subject sequence exists.
fn scan_c_float(input: &str) -> Option<(FloatToken<'_>, usize)> {
    let bytes = input.as_bytes();
    let mut idx = 0;
    while idx < bytes.len() && is_c_space(bytes[idx]) {
        idx += 1;
    }
    if idx >= bytes.len() {
        return None;
    }

    let sign_start = idx;
    let negative = match bytes[idx] {
        b'-' => {
            idx += 1;
            true
        }
        b'+' => {
            idx += 1;
            false
        }
        _ => false,
    };
    if idx >= bytes.len() {
        return None;
    }

    // INF / INFINITY (case-insensitive)
    if bytes[idx..].len() >= 3 && bytes[idx..idx + 3].eq_ignore_ascii_case(b"inf") {
        let end = if bytes[idx..].len() >= 8 && bytes[idx..idx + 8].eq_ignore_ascii_case(b"infinity")
        {
            idx + 8
        } else {
            idx + 3
        };
        return Some((FloatToken::Inf { negative }, end));
    }

    // NAN / NAN(n-char-sequence) (case-insensitive)
    if bytes[idx..].len() >= 3 && bytes[idx..idx + 3].eq_ignore_ascii_case(b"nan") {
        let mut end = idx + 3;
        if bytes.get(end) == Some(&b'(') {
            let mut p = end + 1;
            while p < bytes.len() && (bytes[p].is_ascii_alphanumeric() || bytes[p] == b'_') {
                p += 1;
            }
            if bytes.get(p) == Some(&b')') {
                end = p + 1;
            }
        }
        return Some((FloatToken::Nan { negative }, end));
    }

    // Hexadecimal floating-point: 0x[hex][.hex][p[+-]dec]
    if bytes[idx..].len() >= 2 && bytes[idx] == b'0' && matches!(bytes[idx + 1], b'x' | b'X') {
        if let Some((mantissa_53, exp2, hex_end)) = scan_hex_float(bytes, idx + 2) {
            return Some((
                FloatToken::Hex {
                    negative,
                    mantissa_53,
                    exp2,
                },
                hex_end,
            ));
        }
        // Per ISO C, "0xz" parses "0" and stops at 'x'.
    }

    // Decimal floating-point: [digits][.digits][e[+-]digits]
    let mut pos = idx;
    let mut digit_count = 0usize;
    while pos < bytes.len() && bytes[pos].is_ascii_digit() {
        pos += 1;
        digit_count += 1;
    }
    if pos < bytes.len() && bytes[pos] == b'.' {
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
            digit_count += 1;
        }
    }
    if digit_count == 0 {
        return None;
    }

    if pos < bytes.len() && matches!(bytes[pos], b'e' | b'E') {
        let mut exp_pos = pos + 1;
        if exp_pos < bytes.len() && matches!(bytes[exp_pos], b'+' | b'-') {
            exp_pos += 1;
        }
        let exp_digits_start = exp_pos;
        while exp_pos < bytes.len() && bytes[exp_pos].is_ascii_digit() {
            exp_pos += 1;
        }
        if exp_pos > exp_digits_start {
            pos = exp_pos;
        }
    }

    Some((FloatToken::Decimal(&input[sign_start..pos]), pos))
}

/// Parses hex significand + optional `p` binary exponent starting after `0x`.
fn scan_hex_float(bytes: &[u8], start: usize) -> Option<(u64, i64, usize)> {
    let mut pos = start;
    let mut digits = 0usize;
    let mut mantissa: u64 = 0;
    let mut seen_nonzero = false;
    let mut sticky = false;
    let mut exp_adjust: i64 = 0;
    let mut in_frac = false;

    loop {
        if pos >= bytes.len() {
            break;
        }
        let b = bytes[pos];
        if b == b'.' && !in_frac {
            in_frac = true;
            pos += 1;
            continue;
        }
        let Some(d) = hex_val(b) else {
            break;
        };
        digits += 1;
        pos += 1;

        if !seen_nonzero {
            if d == 0 {
                if in_frac {
                    exp_adjust = exp_adjust.saturating_sub(4);
                }
                continue;
            }
            seen_nonzero = true;
        }

        // Keep up to 15 hex digits (60 bits) in `mantissa`.
        if mantissa <= 0x0FFF_FFFF_FFFF_FFFF {
            mantissa = (mantissa << 4) | u64::from(d);
            if in_frac {
                exp_adjust = exp_adjust.saturating_sub(4);
            }
        } else {
            if d != 0 {
                sticky = true;
            }
            if !in_frac {
                exp_adjust = exp_adjust.saturating_add(4);
            }
        }
    }

    if digits == 0 {
        return None;
    }

    let mut parsed_exp: i64 = 0;
    if pos < bytes.len() && matches!(bytes[pos], b'p' | b'P') {
        let mut ep = pos + 1;
        let exp_neg = match bytes.get(ep) {
            Some(b'-') => {
                ep += 1;
                true
            }
            Some(b'+') => {
                ep += 1;
                false
            }
            _ => false,
        };
        let exp_digits_start = ep;
        let mut acc: i64 = 0;
        while ep < bytes.len() && bytes[ep].is_ascii_digit() {
            acc = acc.saturating_mul(10).saturating_add((bytes[ep] - b'0') as i64);
            ep += 1;
        }
        if ep > exp_digits_start {
            parsed_exp = if exp_neg { -acc } else { acc };
            pos = ep;
        }
    }

    if !seen_nonzero {
        return Some((0, 0, pos));
    }

    // Round 60-bit mantissa + sticky down to 53 bits (IEEE-754 double significand).
    let msb = 63 - mantissa.leading_zeros() as i64;
    let shift = msb - 52;
    let (mantissa_53, final_exp) = if shift > 0 {
        let s = shift as u32;
        let mask = (1u64 << s) - 1;
        let rem = mantissa & mask;
        let half = 1u64 << (s - 1);
        let mut m = mantissa >> s;
        if rem > half || (rem == half && (sticky || (m & 1) != 0)) {
            m += 1;
        }
        (m, parsed_exp.saturating_add(exp_adjust).saturating_add(shift))
    } else {
        (mantissa, parsed_exp.saturating_add(exp_adjust))
    };

    Some((mantissa_53, final_exp, pos))
}

#[inline]
fn two_pow_f64(exp: i64) -> f64 {
    let clamped = exp.clamp(-1022, 1023);
    f64::from_bits(((1023 + clamped) as u64) << 52)
}

fn eval_hex_float_f64(negative: bool, mantissa_53: u64, exp2: i64) -> f64 {
    if mantissa_53 == 0 {
        return if negative { -0.0 } else { 0.0 };
    }
    let mut val = mantissa_53 as f64;
    let mut rem = exp2.clamp(-2500, 2500);
    while rem > 1023 {
        val *= two_pow_f64(1023);
        rem -= 1023;
        if val.is_infinite() {
            break;
        }
    }
    while rem < -1022 {
        val *= two_pow_f64(-1022);
        rem += 1022;
        if val == 0.0 {
            break;
        }
    }
    val *= two_pow_f64(rem);
    if negative { -val } else { val }
}

/// Parses a `double` (`f64`) from `str` in the `"C"` numeric locale.
///
/// Mirrors `vlc_strtod_c(const char *str, char **end)`: expects `.` as the
/// decimal separator regardless of system locale, returning `(value, end_offset)`
/// where `end_offset` is the byte index of the first unparsed byte (`0` if no
/// subject sequence could be parsed, in which case `value` is `0.0`).
pub fn vlc_strtod_c(input: &str) -> (f64, usize) {
    let Some((token, end)) = scan_c_float(input) else {
        return (0.0, 0);
    };
    let val = match token {
        FloatToken::Inf { negative } => {
            if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        }
        FloatToken::Nan { negative } => {
            if negative {
                -f64::NAN
            } else {
                f64::NAN
            }
        }
        FloatToken::Decimal(slice) => slice.parse::<f64>().unwrap_or(0.0),
        FloatToken::Hex {
            negative,
            mantissa_53,
            exp2,
        } => eval_hex_float_f64(negative, mantissa_53, exp2),
    };
    (val, end)
}

/// Convenience variant of [`vlc_strtod_c`] returning `(value, unparsed_suffix)`.
pub fn vlc_strtod_c_rest(input: &str) -> (f64, &str) {
    let (val, end) = vlc_strtod_c(input);
    (val, &input[end..])
}

/// Parses a `double` (`f64`) from `input` in the `"C"` numeric locale,
/// discarding the unparsed suffix (mirrors `vlc_atof_c` in `vlc_charset.h`).
pub fn vlc_atof_c(input: &str) -> f64 {
    vlc_strtod_c(input).0
}

/// Parses a `float` (`f32`) from `input` in the `"C"` numeric locale.
///
/// Mirrors `vlc_strtof_c(const char *str, char **end)`, returning
/// `(value, end_offset)` where `end_offset` is `0` if no valid float prefix
/// was found.
pub fn vlc_strtof_c(input: &str) -> (f32, usize) {
    let Some((token, end)) = scan_c_float(input) else {
        return (0.0, 0);
    };
    let val = match token {
        FloatToken::Inf { negative } => {
            if negative {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            }
        }
        FloatToken::Nan { negative } => {
            if negative {
                -f32::NAN
            } else {
                f32::NAN
            }
        }
        FloatToken::Decimal(slice) => slice.parse::<f32>().unwrap_or(0.0),
        FloatToken::Hex {
            negative,
            mantissa_53,
            exp2,
        } => eval_hex_float_f64(negative, mantissa_53, exp2) as f32,
    };
    (val, end)
}

/// Convenience variant of [`vlc_strtof_c`] returning `(value, unparsed_suffix)`.
pub fn vlc_strtof_c_rest(input: &str) -> (f32, &str) {
    let (val, end) = vlc_strtof_c(input);
    (val, &input[end..])
}

/// Typed argument for C-locale `printf`-family formatters (`vlc_*printf_c`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CFormatArg<'a> {
    Int(i64),
    UInt(u64),
    Float(f64),
    Char(char),
    Str(&'a str),
    Ptr(usize),
}

impl From<i32> for CFormatArg<'_> {
    fn from(v: i32) -> Self {
        Self::Int(i64::from(v))
    }
}

impl From<i64> for CFormatArg<'_> {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}

impl From<isize> for CFormatArg<'_> {
    fn from(v: isize) -> Self {
        Self::Int(v as i64)
    }
}

impl From<u32> for CFormatArg<'_> {
    fn from(v: u32) -> Self {
        Self::UInt(u64::from(v))
    }
}

impl From<u64> for CFormatArg<'_> {
    fn from(v: u64) -> Self {
        Self::UInt(v)
    }
}

impl From<usize> for CFormatArg<'_> {
    fn from(v: usize) -> Self {
        Self::UInt(v as u64)
    }
}

impl From<f32> for CFormatArg<'_> {
    fn from(v: f32) -> Self {
        Self::Float(f64::from(v))
    }
}

impl From<f64> for CFormatArg<'_> {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}

impl From<char> for CFormatArg<'_> {
    fn from(v: char) -> Self {
        Self::Char(v)
    }
}

impl<'a> From<&'a str> for CFormatArg<'a> {
    fn from(v: &'a str) -> Self {
        Self::Str(v)
    }
}

impl<'a> CFormatArg<'a> {
    fn as_i64(self) -> VlcResult<i64> {
        match self {
            Self::Int(v) => Ok(v),
            Self::UInt(v) => Ok(v as i64),
            Self::Char(c) => Ok(c as i64),
            Self::Ptr(p) => Ok(p as i64),
            Self::Float(_) | Self::Str(_) => {
                Err(VlcError::InvalidArg("expected integer printf argument".into()))
            }
        }
    }

    fn as_u64(self) -> VlcResult<u64> {
        match self {
            Self::UInt(v) => Ok(v),
            Self::Int(v) => Ok(v as u64),
            Self::Char(c) => Ok(c as u64),
            Self::Ptr(p) => Ok(p as u64),
            Self::Float(_) | Self::Str(_) => {
                Err(VlcError::InvalidArg("expected unsigned printf argument".into()))
            }
        }
    }

    fn as_f64(self) -> VlcResult<f64> {
        match self {
            Self::Float(v) => Ok(v),
            Self::Int(v) => Ok(v as f64),
            Self::UInt(v) => Ok(v as f64),
            _ => Err(VlcError::InvalidArg("expected floating-point printf argument".into())),
        }
    }
}

#[derive(Default)]
struct PrintfSpec {
    left_align: bool,
    plus_sign: bool,
    space_sign: bool,
    alt_form: bool,
    zero_pad: bool,
    width: Option<usize>,
    precision: Option<usize>,
}

fn parse_uint_digits(bytes: &[u8], pos: &mut usize) -> usize {
    let mut val = 0usize;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        val = val.saturating_mul(10).saturating_add((bytes[*pos] - b'0') as usize);
        *pos += 1;
    }
    val
}

fn next_arg<'a>(args: &[CFormatArg<'a>], idx: &mut usize) -> VlcResult<CFormatArg<'a>> {
    let arg = args
        .get(*idx)
        .copied()
        .ok_or_else(|| VlcError::InvalidArg("insufficient printf arguments".into()))?;
    *idx += 1;
    Ok(arg)
}

fn format_c_exp(abs_val: f64, prec: usize, upper: bool, alt_form: bool) -> String {
    let raw = format!("{abs_val:.prec$e}");
    let (mant, exp_str) = raw.split_once('e').unwrap_or((&raw, "0"));
    let exp_num: i32 = exp_str.parse().unwrap_or(0);
    let e_ch = if upper { 'E' } else { 'e' };
    let exp_sign = if exp_num < 0 { '-' } else { '+' };
    let exp_abs = exp_num.unsigned_abs();
    let mut out = String::from(mant);
    if alt_form && !out.contains('.') {
        out.push('.');
    }
    let _ = write!(out, "{e_ch}{exp_sign}{exp_abs:02}");
    out
}

fn format_c_float_body(abs_val: f64, spec_ch: char, prec: usize, alt_form: bool) -> String {
    if !abs_val.is_finite() {
        let upper = spec_ch.is_ascii_uppercase();
        return if abs_val.is_nan() {
            if upper { "NAN" } else { "nan" }.to_string()
        } else {
            if upper { "INF" } else { "inf" }.to_string()
        };
    }
    match spec_ch {
        'f' | 'F' => {
            let mut s = format!("{abs_val:.prec$}");
            if alt_form && !s.contains('.') {
                s.push('.');
            }
            s
        }
        'e' | 'E' => format_c_exp(abs_val, prec, spec_ch == 'E', alt_form),
        'g' | 'G' => {
            let p = prec.max(1);
            let exp_raw = format!("{abs_val:e}");
            let exp10: i32 = exp_raw
                .split_once('e')
                .and_then(|(_, e)| e.parse().ok())
                .unwrap_or(0);
            let upper = spec_ch == 'G';
            if exp10 < -4 || exp10 >= p as i32 {
                let mut s = format_c_exp(abs_val, p - 1, upper, alt_form);
                if !alt_form {
                    let e_ch = if upper { 'E' } else { 'e' };
                    if let Some((m, e)) = s.split_once(e_ch) {
                        let m_trimmed = trim_c_trailing_zeros(m);
                        s = format!("{m_trimmed}{e_ch}{e}");
                    }
                }
                s
            } else {
                let frac = ((p as i32) - 1 - exp10).max(0) as usize;
                let mut s = format!("{abs_val:.frac$}");
                if !alt_form {
                    s = trim_c_trailing_zeros(&s);
                } else if !s.contains('.') {
                    s.push('.');
                }
                s
            }
        }
        _ => format!("{abs_val}"),
    }
}

fn trim_c_trailing_zeros(s: &str) -> String {
    if !s.contains('.') {
        return s.to_string();
    }
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}

fn apply_numeric_padding(
    out: &mut String,
    prefix: &str,
    body: &str,
    spec: &PrintfSpec,
    allow_zero_pad: bool,
) {
    let total_len = prefix.len() + body.len();
    let pad = spec.width.unwrap_or(0).saturating_sub(total_len);
    if spec.left_align {
        out.push_str(prefix);
        out.push_str(body);
        for _ in 0..pad {
            out.push(' ');
        }
    } else if allow_zero_pad && spec.zero_pad {
        out.push_str(prefix);
        for _ in 0..pad {
            out.push('0');
        }
        out.push_str(body);
    } else {
        for _ in 0..pad {
            out.push(' ');
        }
        out.push_str(prefix);
        out.push_str(body);
    }
}

fn apply_text_padding(out: &mut String, text: &str, spec: &PrintfSpec) {
    let char_len = text.chars().count();
    let pad = spec.width.unwrap_or(0).saturating_sub(char_len);
    if spec.left_align {
        out.push_str(text);
        for _ in 0..pad {
            out.push(' ');
        }
    } else {
        for _ in 0..pad {
            out.push(' ');
        }
        out.push_str(text);
    }
}

fn format_c_spec(
    out: &mut String,
    spec_ch: char,
    spec: &PrintfSpec,
    arg: CFormatArg<'_>,
) -> VlcResult<()> {
    match spec_ch {
        'd' | 'i' => {
            let v = arg.as_i64()?;
            let prefix = if v < 0 {
                "-"
            } else if spec.plus_sign {
                "+"
            } else if spec.space_sign {
                " "
            } else {
                ""
            };
            let mag = v.unsigned_abs();
            let mut body = if spec.precision == Some(0) && mag == 0 {
                String::new()
            } else {
                mag.to_string()
            };
            if let Some(p) = spec.precision {
                while body.len() < p {
                    body.insert(0, '0');
                }
            }
            apply_numeric_padding(out, prefix, &body, spec, spec.precision.is_none());
        }
        'u' | 'o' | 'x' | 'X' => {
            let v = arg.as_u64()?;
            let prefix = if spec.alt_form && v != 0 {
                match spec_ch {
                    'o' => "0",
                    'x' => "0x",
                    'X' => "0X",
                    _ => "",
                }
            } else {
                ""
            };
            let mut body = if spec.precision == Some(0) && v == 0 {
                if spec_ch == 'o' && spec.alt_form {
                    "0".to_string()
                } else {
                    String::new()
                }
            } else {
                match spec_ch {
                    'u' => format!("{v}"),
                    'o' => format!("{v:o}"),
                    'x' => format!("{v:x}"),
                    'X' => format!("{v:X}"),
                    _ => unreachable!(),
                }
            };
            if let Some(p) = spec.precision {
                while body.len() < p {
                    body.insert(0, '0');
                }
            }
            apply_numeric_padding(out, prefix, &body, spec, spec.precision.is_none());
        }
        'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
            let v = arg.as_f64()?;
            let is_neg = v.is_sign_negative() && !v.is_nan();
            let prefix = if is_neg {
                "-"
            } else if spec.plus_sign && !v.is_nan() {
                "+"
            } else if spec.space_sign && !v.is_nan() {
                " "
            } else {
                ""
            };
            let prec = spec.precision.unwrap_or(6);
            let body = format_c_float_body(v.abs(), spec_ch, prec, spec.alt_form);
            apply_numeric_padding(out, prefix, &body, spec, v.is_finite());
        }
        'c' => {
            let ch = match arg {
                CFormatArg::Char(c) => c,
                CFormatArg::Int(v) => char::from_u32(v as u32).unwrap_or('\u{FFFD}'),
                CFormatArg::UInt(v) => char::from_u32(v as u32).unwrap_or('\u{FFFD}'),
                _ => return Err(VlcError::InvalidArg("expected char printf argument".into())),
            };
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            apply_text_padding(out, s, spec);
        }
        's' => {
            let s = match arg {
                CFormatArg::Str(s) => s,
                _ => return Err(VlcError::InvalidArg("expected string printf argument".into())),
            };
            let truncated = match spec.precision {
                Some(max_chars) => match s.char_indices().nth(max_chars) {
                    Some((byte_idx, _)) => &s[..byte_idx],
                    None => s,
                },
                None => s,
            };
            apply_text_padding(out, truncated, spec);
        }
        'p' => {
            let addr = match arg {
                CFormatArg::Ptr(p) => p as u64,
                CFormatArg::UInt(p) => p,
                CFormatArg::Int(p) => p as u64,
                _ => return Err(VlcError::InvalidArg("expected pointer printf argument".into())),
            };
            let body = format!("{addr:x}");
            apply_numeric_padding(out, "0x", &body, spec, false);
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported printf conversion specifier '%{other}'"
            )));
        }
    }
    Ok(())
}

/// Formats `format` with `args` using the `"C"` numeric locale.
///
/// Mirrors `vlc_vasprintf_c(char **ret, const char *format, va_list ap)` from
/// `src/text/charset.c`, returning the formatted `String`.
pub fn vlc_vasprintf_c(format: &str, args: &[CFormatArg<'_>]) -> VlcResult<String> {
    let bytes = format.as_bytes();
    let mut out = String::with_capacity(format.len());
    let mut pos = 0usize;
    let mut arg_idx = 0usize;

    while pos < bytes.len() {
        if bytes[pos] != b'%' {
            let ch = format[pos..].chars().next().unwrap();
            out.push(ch);
            pos += ch.len_utf8();
            continue;
        }
        pos += 1;
        if pos >= bytes.len() {
            return Err(VlcError::InvalidArg("dangling '%' in format string".into()));
        }
        if bytes[pos] == b'%' {
            out.push('%');
            pos += 1;
            continue;
        }

        let mut spec = PrintfSpec::default();
        while pos < bytes.len() {
            match bytes[pos] {
                b'-' => spec.left_align = true,
                b'+' => spec.plus_sign = true,
                b' ' => spec.space_sign = true,
                b'#' => spec.alt_form = true,
                b'0' => spec.zero_pad = true,
                _ => break,
            }
            pos += 1;
        }

        if pos < bytes.len() && bytes[pos] == b'*' {
            pos += 1;
            let w = next_arg(args, &mut arg_idx)?.as_i64()?;
            if w < 0 {
                spec.left_align = true;
                spec.width = Some(w.unsigned_abs() as usize);
            } else {
                spec.width = Some(w as usize);
            }
        } else if pos < bytes.len() && bytes[pos].is_ascii_digit() {
            spec.width = Some(parse_uint_digits(bytes, &mut pos));
        }

        if pos < bytes.len() && bytes[pos] == b'.' {
            pos += 1;
            if pos < bytes.len() && bytes[pos] == b'*' {
                pos += 1;
                let p = next_arg(args, &mut arg_idx)?.as_i64()?;
                spec.precision = if p >= 0 { Some(p as usize) } else { None };
            } else {
                spec.precision = Some(parse_uint_digits(bytes, &mut pos));
            }
        }

        // Skip C length modifiers (hh, h, l, ll, z, j, t, L).
        if pos < bytes.len() {
            match bytes[pos] {
                b'h' => {
                    pos += 1;
                    if pos < bytes.len() && bytes[pos] == b'h' {
                        pos += 1;
                    }
                }
                b'l' => {
                    pos += 1;
                    if pos < bytes.len() && bytes[pos] == b'l' {
                        pos += 1;
                    }
                }
                b'z' | b'j' | b't' | b'L' => pos += 1,
                _ => {}
            }
        }

        if pos >= bytes.len() {
            return Err(VlcError::InvalidArg("incomplete '%' conversion specifier".into()));
        }
        let spec_ch = format[pos..].chars().next().unwrap();
        pos += spec_ch.len_utf8();
        let arg = next_arg(args, &mut arg_idx)?;
        format_c_spec(&mut out, spec_ch, &spec, arg)?;
    }

    Ok(out)
}

/// Formats `format` with `args` using the `"C"` numeric locale.
///
/// Mirrors `vlc_asprintf_c(char **ret, const char *format, ...)`.
pub fn vlc_asprintf_c(format: &str, args: &[CFormatArg<'_>]) -> VlcResult<String> {
    vlc_vasprintf_c(format, args)
}

/// Formats `format` with `args` in the `"C"` numeric locale and writes the
/// resulting bytes to `writer`.
///
/// Mirrors `vlc_vfprintf_c(FILE *f, const char *format, va_list ap)`, returning
/// the number of bytes written.
pub fn vlc_vfprintf_c<W: Write>(
    writer: &mut W,
    format: &str,
    args: &[CFormatArg<'_>],
) -> VlcResult<usize> {
    let formatted = vlc_vasprintf_c(format, args)?;
    writer
        .write_all(formatted.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(formatted.len())
}

/// Formats `format` with `args` in the `"C"` numeric locale and writes the
/// resulting bytes to `writer`.
///
/// Mirrors `vlc_fprintf_c(FILE *f, const char *format, ...)`, returning
/// the number of bytes written.
pub fn vlc_fprintf_c<W: Write>(
    writer: &mut W,
    format: &str,
    args: &[CFormatArg<'_>],
) -> VlcResult<usize> {
    vlc_vfprintf_c(writer, format, args)
}

/// Value produced by [`vlc_vsscanf_c`] / [`vlc_sscanf_c`].
#[derive(Debug, Clone, PartialEq)]
pub enum CScanValue {
    Int(i64),
    UInt(u64),
    Float(f64),
    String(String),
}

impl CScanValue {
    pub fn as_int(&self) -> Option<i64> {
        match *self {
            Self::Int(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_uint(&self) -> Option<u64> {
        match *self {
            Self::UInt(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match *self {
            Self::Float(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn skip_c_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && is_c_space(bytes[*pos]) {
        *pos += 1;
    }
}

fn scan_c_signed_int(slice: &str, radix: Option<u32>) -> Option<(i64, usize)> {
    let bytes = slice.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut pos = 0;
    let negative = match bytes[0] {
        b'-' => {
            pos += 1;
            true
        }
        b'+' => {
            pos += 1;
            false
        }
        _ => false,
    };
    let base = match radix {
        Some(r) => r,
        None => {
            if bytes[pos..].len() >= 2
                && bytes[pos] == b'0'
                && matches!(bytes[pos + 1], b'x' | b'X')
            {
                // Only treat as 0x prefix if a hex digit follows (else it's decimal '0').
                if bytes.get(pos + 2).is_some_and(|b| hex_val(*b).is_some()) {
                    pos += 2;
                    16
                } else {
                    10
                }
            } else if bytes.get(pos) == Some(&b'0') {
                8
            } else {
                10
            }
        }
    };

    let digit_start = pos;
    let mut acc: u64 = 0;
    while pos < bytes.len() {
        let Some(d) = hex_val(bytes[pos]) else {
            break;
        };
        if u32::from(d) >= base {
            break;
        }
        acc = acc.saturating_mul(u64::from(base)).saturating_add(u64::from(d));
        pos += 1;
    }
    if pos == digit_start {
        return None;
    }
    let val = if negative {
        (acc as i64).wrapping_neg()
    } else {
        acc as i64
    };
    Some((val, pos))
}

fn scan_c_unsigned_int(slice: &str, base: u32) -> Option<(u64, usize)> {
    let bytes = slice.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut pos = 0;
    let negative = match bytes[0] {
        b'-' => {
            pos += 1;
            true
        }
        b'+' => {
            pos += 1;
            false
        }
        _ => false,
    };
    if base == 16
        && bytes[pos..].len() >= 2
        && bytes[pos] == b'0'
        && matches!(bytes[pos + 1], b'x' | b'X')
        && bytes.get(pos + 2).is_some_and(|b| hex_val(*b).is_some())
    {
        pos += 2;
    }
    let digit_start = pos;
    let mut acc: u64 = 0;
    while pos < bytes.len() {
        let Some(d) = hex_val(bytes[pos]) else {
            break;
        };
        if u32::from(d) >= base {
            break;
        }
        acc = acc.saturating_mul(u64::from(base)).saturating_add(u64::from(d));
        pos += 1;
    }
    if pos == digit_start {
        return None;
    }
    let val = if negative { acc.wrapping_neg() } else { acc };
    Some((val, pos))
}

fn parse_scanset(fmt: &str, fpos: &mut usize) -> VlcResult<(bool, Vec<(u8, u8)>)> {
    let bytes = fmt.as_bytes();
    if *fpos >= bytes.len() {
        return Err(VlcError::InvalidArg("unterminated '[' scanset".into()));
    }
    let negated = if bytes[*fpos] == b'^' {
        *fpos += 1;
        true
    } else {
        false
    };
    let mut ranges = Vec::new();
    let mut first = true;
    while *fpos < bytes.len() {
        let b = bytes[*fpos];
        if b == b']' && !first {
            *fpos += 1;
            return Ok((negated, ranges));
        }
        first = false;
        if *fpos + 2 < bytes.len() && bytes[*fpos + 1] == b'-' && bytes[*fpos + 2] != b']' {
            let lo = b.min(bytes[*fpos + 2]);
            let hi = b.max(bytes[*fpos + 2]);
            ranges.push((lo, hi));
            *fpos += 3;
        } else {
            ranges.push((b, b));
            *fpos += 1;
        }
    }
    Err(VlcError::InvalidArg("unterminated '[' scanset".into()))
}

fn scanset_contains(b: u8, negated: bool, ranges: &[(u8, u8)]) -> bool {
    let matched = ranges.iter().any(|&(lo, hi)| b >= lo && b <= hi);
    if negated { !matched } else { matched }
}

/// Scans `buf` according to a `scanf`-style `format` string using the `"C"`
/// numeric locale.
///
/// Mirrors `vlc_vsscanf_c(const char *buf, const char *format, va_list ap)`
/// from `src/text/charset.c`. Returns the vector of assigned values on success,
/// or `Err(VlcError::Eof)` if input failure occurs before any conversion.
pub fn vlc_vsscanf_c(buf: &str, format: &str) -> VlcResult<Vec<CScanValue>> {
    let ibytes = buf.as_bytes();
    let fbytes = format.as_bytes();
    let mut ipos = 0usize;
    let mut fpos = 0usize;
    let mut results = Vec::new();

    while fpos < fbytes.len() {
        if is_c_space(fbytes[fpos]) {
            while fpos < fbytes.len() && is_c_space(fbytes[fpos]) {
                fpos += 1;
            }
            skip_c_ws(ibytes, &mut ipos);
            continue;
        }

        if fbytes[fpos] != b'%' {
            if ipos >= ibytes.len() {
                return if results.is_empty() {
                    Err(VlcError::Eof)
                } else {
                    Ok(results)
                };
            }
            if ibytes[ipos] != fbytes[fpos] {
                return Ok(results);
            }
            ipos += 1;
            fpos += 1;
            continue;
        }

        fpos += 1;
        if fpos >= fbytes.len() {
            return Err(VlcError::InvalidArg("dangling '%' in scanf format".into()));
        }
        if fbytes[fpos] == b'%' {
            if ipos >= ibytes.len() {
                return if results.is_empty() {
                    Err(VlcError::Eof)
                } else {
                    Ok(results)
                };
            }
            if ibytes[ipos] != b'%' {
                return Ok(results);
            }
            ipos += 1;
            fpos += 1;
            continue;
        }

        let suppress = if fbytes[fpos] == b'*' {
            fpos += 1;
            true
        } else {
            false
        };

        let width = if fpos < fbytes.len() && fbytes[fpos].is_ascii_digit() {
            Some(parse_uint_digits(fbytes, &mut fpos))
        } else {
            None
        };

        if fpos < fbytes.len() {
            match fbytes[fpos] {
                b'h' => {
                    fpos += 1;
                    if fpos < fbytes.len() && fbytes[fpos] == b'h' {
                        fpos += 1;
                    }
                }
                b'l' => {
                    fpos += 1;
                    if fpos < fbytes.len() && fbytes[fpos] == b'l' {
                        fpos += 1;
                    }
                }
                b'z' | b'j' | b't' | b'L' => fpos += 1,
                _ => {}
            }
        }

        if fpos >= fbytes.len() {
            return Err(VlcError::InvalidArg("incomplete '%' scanf specifier".into()));
        }

        let spec = fbytes[fpos];
        fpos += 1;

        if spec == b'n' {
            if !suppress {
                results.push(CScanValue::Int(ipos as i64));
            }
            continue;
        }

        if !matches!(spec, b'c' | b'[') {
            skip_c_ws(ibytes, &mut ipos);
        }

        if ipos >= ibytes.len() {
            return if results.is_empty() {
                Err(VlcError::Eof)
            } else {
                Ok(results)
            };
        }

        let mut field_limit = match width {
            Some(w) if w > 0 => (ipos + w).min(ibytes.len()),
            _ => ibytes.len(),
        };
        while field_limit > ipos && !buf.is_char_boundary(field_limit) {
            field_limit -= 1;
        }

        match spec {
            b'd' | b'i' => {
                let radix = if spec == b'd' { Some(10) } else { None };
                let Some((val, used)) = scan_c_signed_int(&buf[ipos..field_limit], radix) else {
                    return Ok(results);
                };
                ipos += used;
                if !suppress {
                    results.push(CScanValue::Int(val));
                }
            }
            b'u' | b'o' | b'x' | b'X' => {
                let base = match spec {
                    b'u' => 10,
                    b'o' => 8,
                    _ => 16,
                };
                let Some((val, used)) = scan_c_unsigned_int(&buf[ipos..field_limit], base) else {
                    return Ok(results);
                };
                ipos += used;
                if !suppress {
                    results.push(CScanValue::UInt(val));
                }
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let (val, used) = vlc_strtod_c(&buf[ipos..field_limit]);
                if used == 0 {
                    return Ok(results);
                }
                ipos += used;
                if !suppress {
                    results.push(CScanValue::Float(val));
                }
            }
            b's' => {
                let start = ipos;
                while ipos < field_limit && !is_c_space(ibytes[ipos]) {
                    ipos += 1;
                }
                if ipos == start {
                    return Ok(results);
                }
                if !suppress {
                    results.push(CScanValue::String(buf[start..ipos].to_string()));
                }
            }
            b'c' => {
                let count = width.unwrap_or(1);
                let mut end = ipos;
                let mut chars_read = 0usize;
                while chars_read < count && end < ibytes.len() {
                    let ch = buf[end..].chars().next().unwrap();
                    end += ch.len_utf8();
                    chars_read += 1;
                }
                if chars_read < count {
                    return if results.is_empty() {
                        Err(VlcError::Eof)
                    } else {
                        Ok(results)
                    };
                }
                if !suppress {
                    results.push(CScanValue::String(buf[ipos..end].to_string()));
                }
                ipos = end;
            }
            b'[' => {
                let (negated, ranges) = parse_scanset(format, &mut fpos)?;
                let start = ipos;
                while ipos < field_limit && scanset_contains(ibytes[ipos], negated, &ranges) {
                    ipos += 1;
                }
                while ipos > start && !buf.is_char_boundary(ipos) {
                    ipos -= 1;
                }
                if ipos == start {
                    return Ok(results);
                }
                if !suppress {
                    results.push(CScanValue::String(buf[start..ipos].to_string()));
                }
            }
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported scanf conversion specifier '%{}'",
                    other as char
                )));
            }
        }
    }

    Ok(results)
}

/// Scans `buf` according to a `scanf`-style `format` string using the `"C"`
/// numeric locale.
///
/// Mirrors `vlc_sscanf_c(const char *buf, const char *format, ...)`.
pub fn vlc_sscanf_c(buf: &str, format: &str) -> VlcResult<Vec<CScanValue>> {
    vlc_vsscanf_c(buf, format)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strtod_and_strtof_c_locale() {
        assert_eq!(vlc_strtod_c("  -12.5e2ms"), (-1250.0, 9));
        assert_eq!(vlc_atof_c("3.25"), 3.25);
        // Comma is NOT a decimal point in C locale.
        assert_eq!(vlc_strtod_c("1,23"), (1.0, 1));
        assert_eq!(vlc_strtod_c("0x1.8p1!"), (3.0, 7));
        assert_eq!(vlc_strtod_c("0xz"), (0.0, 1));
        assert_eq!(vlc_strtod_c("invalid"), (0.0, 0));
        assert_eq!(vlc_strtod_c("1e+"), (1.0, 1));

        let (inf, end_inf) = vlc_strtod_c("-InFiNiTy!");
        assert!(inf.is_infinite() && inf.is_sign_negative());
        assert_eq!(end_inf, 9);

        let (nan_val, end_nan) = vlc_strtod_c("nan(42)x");
        assert!(nan_val.is_nan());
        assert_eq!(end_nan, 7);

        let (f, fend) = vlc_strtof_c("0.5abc");
        assert!((f - 0.5).abs() < 1e-6);
        assert_eq!(fend, 3);
    }

    #[test]
    fn test_asprintf_and_fprintf_c_locale() {
        let s = vlc_asprintf_c(
            "v=%.2f exp=%.2e g=%g hex=%#06x str=%.3s",
            &[
                CFormatArg::from(-3.5_f64),
                CFormatArg::from(125.0_f64),
                CFormatArg::from(0.005_f64),
                CFormatArg::from(0x2a_u32),
                CFormatArg::from("hello"),
            ],
        )
        .unwrap();
        assert_eq!(s, "v=-3.50 exp=1.25e+02 g=0.005 hex=0x002a str=hel");

        let mut buf = Vec::new();
        let n = vlc_fprintf_c(&mut buf, "%+d:%.1f%%", &[42_i32.into(), 1.5_f64.into()]).unwrap();
        assert_eq!(n, 8);
        assert_eq!(String::from_utf8(buf).unwrap(), "+42:1.5%");
    }

    #[test]
    fn test_sscanf_c_locale() {
        let vals = vlc_sscanf_c(
            "  -42 0x1a 3.125,tail",
            "%d %i %lf,%[^!]",
        )
        .unwrap();
        assert_eq!(
            vals,
            vec![
                CScanValue::Int(-42),
                CScanValue::Int(26),
                CScanValue::Float(3.125),
                CScanValue::String("tail".into()),
            ]
        );

        let width_vals = vlc_sscanf_c("12345abc", "%3d%*2d%n%s").unwrap();
        assert_eq!(
            width_vals,
            vec![
                CScanValue::Int(123),
                CScanValue::Int(5),
                CScanValue::String("abc".into()),
            ]
        );

        // Input failure vs matching failure.
        assert_eq!(vlc_vsscanf_c("   ", "%d"), Err(VlcError::Eof));
        assert_eq!(vlc_vsscanf_c("abc", "%d"), Ok(Vec::new()));
    }
}
