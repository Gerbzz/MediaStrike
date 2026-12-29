//! Pure-Rust port of `videolan/vlc` `include/vlc_strings.h` (and its string/formatting
//! helpers implemented in `src/text/strings.c`).
//!
//! Upstream provenance:
//! - File: `include/vlc_strings.h` (and `src/text/strings.c` behavioral semantics)
//! - Copyright (C) 2006 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Converts an ASCII lowercase letter to uppercase; all other bytes are unchanged.
///
/// Mirrors `vlc_ascii_toupper` in `include/vlc_strings.h`.
#[inline]
pub const fn vlc_ascii_toupper(c: u8) -> u8 {
    if c >= b'a' && c <= b'z' {
        c - (b'a' - b'A')
    } else {
        c
    }
}

/// Converts an ASCII uppercase letter to lowercase; all other bytes are unchanged.
///
/// Mirrors `vlc_ascii_tolower` in `include/vlc_strings.h`.
#[inline]
pub const fn vlc_ascii_tolower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        c + (b'a' - b'A')
    } else {
        c
    }
}

/// Compares two strings ignoring ASCII case.
///
/// Non-ASCII bytes are compared directly without locale-dependent case folding.
/// Mirrors `vlc_ascii_strcasecmp` in `include/vlc_strings.h`.
pub fn vlc_ascii_strcasecmp(s1: &str, s2: &str) -> i32 {
    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    let len = b1.len().min(b2.len());
    for i in 0..len {
        let d = (vlc_ascii_tolower(b1[i]) as i32) - (vlc_ascii_tolower(b2[i]) as i32);
        if d != 0 {
            return d;
        }
    }
    if b1.len() == b2.len() {
        0
    } else if b1.len() < b2.len() {
        -(vlc_ascii_tolower(b2[len]) as i32)
    } else {
        vlc_ascii_tolower(b1[len]) as i32
    }
}

/// Compares at most `n` bytes of two strings ignoring ASCII case.
///
/// Non-ASCII bytes are compared directly without locale-dependent case folding.
/// Mirrors `vlc_ascii_strncasecmp` in `include/vlc_strings.h`.
pub fn vlc_ascii_strncasecmp(s1: &str, s2: &str, n: usize) -> i32 {
    if n == 0 {
        return 0;
    }
    let b1 = s1.as_bytes();
    let b2 = s2.as_bytes();
    let max_cmp = b1.len().min(b2.len()).min(n);
    for i in 0..max_cmp {
        let d = (vlc_ascii_tolower(b1[i]) as i32) - (vlc_ascii_tolower(b2[i]) as i32);
        if d != 0 {
            return d;
        }
    }
    if max_cmp == n || b1.len() == b2.len() {
        0
    } else if b1.len() < b2.len() {
        -(vlc_ascii_tolower(b2[max_cmp]) as i32)
    } else {
        vlc_ascii_tolower(b1[max_cmp]) as i32
    }
}

struct XmlEntity {
    entity: &'static str,
    ch: &'static str,
}

/// Sorted alphabetically by `entity` (matching `xml_entities` in `src/text/strings.c`).
const XML_ENTITIES: &[XmlEntity] = &[
    XmlEntity { entity: "AElig;", ch: "Æ" },
    XmlEntity { entity: "Aacute;", ch: "Á" },
    XmlEntity { entity: "Acirc;", ch: "Â" },
    XmlEntity { entity: "Agrave;", ch: "À" },
    XmlEntity { entity: "Aring;", ch: "Å" },
    XmlEntity { entity: "Atilde;", ch: "Ã" },
    XmlEntity { entity: "Auml;", ch: "Ä" },
    XmlEntity { entity: "Ccedil;", ch: "Ç" },
    XmlEntity { entity: "Dagger;", ch: "‡" },
    XmlEntity { entity: "ETH;", ch: "Ð" },
    XmlEntity { entity: "Eacute;", ch: "É" },
    XmlEntity { entity: "Ecirc;", ch: "Ê" },
    XmlEntity { entity: "Egrave;", ch: "È" },
    XmlEntity { entity: "Euml;", ch: "Ë" },
    XmlEntity { entity: "Iacute;", ch: "Í" },
    XmlEntity { entity: "Icirc;", ch: "Î" },
    XmlEntity { entity: "Igrave;", ch: "Ì" },
    XmlEntity { entity: "Iuml;", ch: "Ï" },
    XmlEntity { entity: "Ntilde;", ch: "Ñ" },
    XmlEntity { entity: "OElig;", ch: "Œ" },
    XmlEntity { entity: "Oacute;", ch: "Ó" },
    XmlEntity { entity: "Ocirc;", ch: "Ô" },
    XmlEntity { entity: "Ograve;", ch: "Ò" },
    XmlEntity { entity: "Oslash;", ch: "Ø" },
    XmlEntity { entity: "Otilde;", ch: "Õ" },
    XmlEntity { entity: "Ouml;", ch: "Ö" },
    XmlEntity { entity: "Scaron;", ch: "Š" },
    XmlEntity { entity: "THORN;", ch: "Þ" },
    XmlEntity { entity: "Uacute;", ch: "Ú" },
    XmlEntity { entity: "Ucirc;", ch: "Û" },
    XmlEntity { entity: "Ugrave;", ch: "Ù" },
    XmlEntity { entity: "Uuml;", ch: "Ü" },
    XmlEntity { entity: "Yacute;", ch: "Ý" },
    XmlEntity { entity: "Yuml;", ch: "Ÿ" },
    XmlEntity { entity: "aacute;", ch: "á" },
    XmlEntity { entity: "acirc;", ch: "â" },
    XmlEntity { entity: "acute;", ch: "´" },
    XmlEntity { entity: "aelig;", ch: "æ" },
    XmlEntity { entity: "agrave;", ch: "à" },
    XmlEntity { entity: "amp;", ch: "&" },
    XmlEntity { entity: "apos;", ch: "'" },
    XmlEntity { entity: "aring;", ch: "å" },
    XmlEntity { entity: "atilde;", ch: "ã" },
    XmlEntity { entity: "auml;", ch: "ä" },
    XmlEntity { entity: "bdquo;", ch: "„" },
    XmlEntity { entity: "brvbar;", ch: "¦" },
    XmlEntity { entity: "ccedil;", ch: "ç" },
    XmlEntity { entity: "cedil;", ch: "¸" },
    XmlEntity { entity: "cent;", ch: "¢" },
    XmlEntity { entity: "circ;", ch: "ˆ" },
    XmlEntity { entity: "copy;", ch: "©" },
    XmlEntity { entity: "curren;", ch: "¤" },
    XmlEntity { entity: "dagger;", ch: "†" },
    XmlEntity { entity: "deg;", ch: "°" },
    XmlEntity { entity: "divide;", ch: "÷" },
    XmlEntity { entity: "eacute;", ch: "é" },
    XmlEntity { entity: "ecirc;", ch: "ê" },
    XmlEntity { entity: "egrave;", ch: "è" },
    XmlEntity { entity: "eth;", ch: "ð" },
    XmlEntity { entity: "euml;", ch: "ë" },
    XmlEntity { entity: "euro;", ch: "€" },
    XmlEntity { entity: "frac12;", ch: "½" },
    XmlEntity { entity: "frac14;", ch: "¼" },
    XmlEntity { entity: "frac34;", ch: "¾" },
    XmlEntity { entity: "gt;", ch: ">" },
    XmlEntity { entity: "hellip;", ch: "…" },
    XmlEntity { entity: "iacute;", ch: "í" },
    XmlEntity { entity: "icirc;", ch: "î" },
    XmlEntity { entity: "iexcl;", ch: "¡" },
    XmlEntity { entity: "igrave;", ch: "ì" },
    XmlEntity { entity: "iquest;", ch: "¿" },
    XmlEntity { entity: "iuml;", ch: "ï" },
    XmlEntity { entity: "laquo;", ch: "«" },
    XmlEntity { entity: "ldquo;", ch: "“" },
    XmlEntity { entity: "lsaquo;", ch: "‹" },
    XmlEntity { entity: "lsquo;", ch: "‘" },
    XmlEntity { entity: "lt;", ch: "<" },
    XmlEntity { entity: "macr;", ch: "¯" },
    XmlEntity { entity: "mdash;", ch: "—" },
    XmlEntity { entity: "micro;", ch: "µ" },
    XmlEntity { entity: "middot;", ch: "·" },
    XmlEntity { entity: "nbsp;", ch: "\u{00A0}" },
    XmlEntity { entity: "ndash;", ch: "–" },
    XmlEntity { entity: "not;", ch: "¬" },
    XmlEntity { entity: "ntilde;", ch: "ñ" },
    XmlEntity { entity: "oacute;", ch: "ó" },
    XmlEntity { entity: "ocirc;", ch: "ô" },
    XmlEntity { entity: "oelig;", ch: "œ" },
    XmlEntity { entity: "ograve;", ch: "ò" },
    XmlEntity { entity: "ordf;", ch: "ª" },
    XmlEntity { entity: "ordm;", ch: "º" },
    XmlEntity { entity: "oslash;", ch: "ø" },
    XmlEntity { entity: "otilde;", ch: "õ" },
    XmlEntity { entity: "ouml;", ch: "ö" },
    XmlEntity { entity: "para;", ch: "¶" },
    XmlEntity { entity: "permil;", ch: "‰" },
    XmlEntity { entity: "plusmn;", ch: "±" },
    XmlEntity { entity: "pound;", ch: "£" },
    XmlEntity { entity: "quot;", ch: "\"" },
    XmlEntity { entity: "raquo;", ch: "»" },
    XmlEntity { entity: "rdquo;", ch: "”" },
    XmlEntity { entity: "reg;", ch: "®" },
    XmlEntity { entity: "rsaquo;", ch: "›" },
    XmlEntity { entity: "rsquo;", ch: "’" },
    XmlEntity { entity: "sbquo;", ch: "‚" },
    XmlEntity { entity: "scaron;", ch: "š" },
    XmlEntity { entity: "sect;", ch: "§" },
    XmlEntity { entity: "shy;", ch: "\u{00AD}" },
    XmlEntity { entity: "sup1;", ch: "¹" },
    XmlEntity { entity: "sup2;", ch: "²" },
    XmlEntity { entity: "sup3;", ch: "³" },
    XmlEntity { entity: "szlig;", ch: "ß" },
    XmlEntity { entity: "thorn;", ch: "þ" },
    XmlEntity { entity: "tilde;", ch: "˜" },
    XmlEntity { entity: "times;", ch: "×" },
    XmlEntity { entity: "trade;", ch: "™" },
    XmlEntity { entity: "uacute;", ch: "ú" },
    XmlEntity { entity: "ucirc;", ch: "û" },
    XmlEntity { entity: "ugrave;", ch: "ù" },
    XmlEntity { entity: "uml;", ch: "¨" },
    XmlEntity { entity: "uuml;", ch: "ü" },
    XmlEntity { entity: "yacute;", ch: "ý" },
    XmlEntity { entity: "yen;", ch: "¥" },
    XmlEntity { entity: "yuml;", ch: "ÿ" },
];

/// Decodes XML named entities and numeric character references (`&#DDD;` and `&#xHHHH;`).
///
/// Mirrors `vlc_xml_decode` in `include/vlc_strings.h` / `src/text/strings.c`.
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();

    while i < bytes.len() {
        if bytes[i] == b'&' {
            let rest = &input[i + 1..];
            if let Some(after_hash) = rest.strip_prefix('#') {
                let (is_hex, after_prefix, prefix_len) = if let Some(s) = after_hash.strip_prefix('x') {
                    (true, s, 2)
                } else {
                    (false, after_hash, 1)
                };
                let digit_len = after_prefix
                    .bytes()
                    .take_while(|b| {
                        if is_hex {
                            b.is_ascii_hexdigit()
                        } else {
                            b.is_ascii_digit()
                        }
                    })
                    .count();
                if after_prefix.as_bytes().get(digit_len) == Some(&b';') {
                    let digits = &after_prefix[..digit_len];
                    let cp = if digits.is_empty() {
                        Some(0u32)
                    } else {
                        u32::from_str_radix(digits, if is_hex { 16 } else { 10 }).ok()
                    };
                    if let Some(cp) = cp {
                        if cp != 0 {
                            if let Some(ch) = char::from_u32(cp) {
                                out.push(ch);
                            }
                        }
                    }
                    i += 1 + prefix_len + digit_len + 1;
                    continue;
                }
            } else if let Ok(idx) = XML_ENTITIES.binary_search_by(|ent| {
                if rest.starts_with(ent.entity) {
                    Ordering::Equal
                } else {
                    ent.entity.cmp(rest)
                }
            }) {
                let ent = &XML_ENTITIES[idx];
                out.push_str(ent.ch);
                i += 1 + ent.entity.len();
                continue;
            }
            out.push('&');
            i += 1;
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    out
}

/// Decodes XML entities in place on an existing `String`.
pub fn vlc_xml_decode_in_place(s: &mut String) {
    let decoded = vlc_xml_decode(s);
    *s = decoded;
}

/// Encodes unsafe XML characters and C1 controls into XML entities / numerical character
/// references, stripping disallowed C0 control characters (except `\t`, `\n`, `\r`).
///
/// Mirrors `vlc_xml_encode` in `include/vlc_strings.h` / `src/text/strings.c`.
pub fn vlc_xml_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        let cp = ch as u32;
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => out.push(ch),
            _ => {
                if cp < 32 {
                    continue;
                }
                if (128..160).contains(&cp) {
                    out.push_str(&format!("&#{cp};"));
                } else {
                    out.push(ch);
                }
            }
        }
    }
    out
}

/// Byte-slice variant of `vlc_xml_encode` that returns `Err(VlcError::InvalidArg)` if `input`
/// is not valid UTF-8 (matching `EILSEQ` in C).
pub fn vlc_xml_encode_bytes(input: &[u8]) -> VlcResult<String> {
    let s = std::str::from_utf8(input)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 sequence: {e}")))?;
    Ok(vlc_xml_encode(s))
}

/// Encodes binary data as a lowercase hexadecimal string.
///
/// Mirrors `vlc_hex_encode_binary` in `include/vlc_strings.h`.
pub fn vlc_hex_encode_binary(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Encodes binary data into Base64.
///
/// Mirrors `vlc_b64_encode_binary` in `include/vlc_strings.h`.
pub fn vlc_b64_encode_binary(src: &[u8]) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((src.len() + 2) / 3) * 4);
    let mut chunks = src.chunks_exact(3);
    for chunk in &mut chunks {
        let v = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(B64[(v >> 18) as usize] as char);
        out.push(B64[((v >> 12) & 0x3f) as usize] as char);
        out.push(B64[((v >> 6) & 0x3f) as usize] as char);
        out.push(B64[(v & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v = ((rem[0] as u16) << 8) | (rem[1] as u16);
            out.push(B64[(v >> 10) as usize] as char);
            out.push(B64[((v >> 4) & 0x3f) as usize] as char);
            out.push(B64[((v << 2) & 0x3f) as usize] as char);
            out.push('=');
        }
        1 => {
            let v = rem[0];
            out.push(B64[(v >> 2) as usize] as char);
            out.push(B64[((v << 4) & 0x3f) as usize] as char);
            out.push('=');
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Encodes a string into Base64.
///
/// Mirrors `vlc_b64_encode` in `include/vlc_strings.h`.
pub fn vlc_b64_encode(src: &str) -> String {
    vlc_b64_encode_binary(src.as_bytes())
}

const B64_DECODE_TABLE: [i8; 256] = [
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 62, -1, -1, -1, 63,
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, -1, -1, -1, -1, -1, -1,
    -1,  0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14,
    15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, -1, -1, -1, -1, -1,
    -1, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40,
    41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1,
];

/// Decodes a Base64 string into an existing caller-supplied byte buffer, returning the number
/// of bytes written.
///
/// Mirrors `vlc_b64_decode_binary_to_buffer` in `include/vlc_strings.h`.
pub fn vlc_b64_decode_binary_to_buffer(dst: &mut [u8], src: &str) -> usize {
    let mut out_idx = 0usize;
    let mut prev: u8 = 0;
    let mut shift: u32 = 0;

    for &b in src.as_bytes() {
        if out_idx >= dst.len() {
            break;
        }
        let cur = B64_DECODE_TABLE[b as usize];
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            dst[out_idx] = prev.wrapping_shl(shift) | (cur_u8 >> (6 - shift));
            out_idx += 1;
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }

    out_idx
}

/// Decodes a Base64 string into a newly allocated byte vector.
///
/// Mirrors `vlc_b64_decode_binary` in `include/vlc_strings.h`.
pub fn vlc_b64_decode_binary(src: &str) -> Vec<u8> {
    let mut dst = vec![0u8; src.len()];
    let written = vlc_b64_decode_binary_to_buffer(&mut dst, src);
    dst.truncate(written);
    dst
}

/// Decodes a Base64 string into a UTF-8 `String`.
///
/// Mirrors `vlc_b64_decode` in `include/vlc_strings.h`.
pub fn vlc_b64_decode(src: &str) -> VlcResult<String> {
    let bytes = vlc_b64_decode_binary(src);
    String::from_utf8(bytes)
        .map_err(|e| VlcError::InvalidArg(format!("decoded base64 is not valid UTF-8: {e}")))
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Converts days since 1970-01-01 into `(year, month 1..=12, day 1..=31)` using Howard
/// Hinnant's civil-from-days algorithm.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn day_of_year(year: i64, month: u32, day: u32) -> u32 {
    const CUM_DAYS: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let idx = (month.saturating_sub(1) as usize).min(11);
    let leap_bonus = if is_leap_year(year) && month > 2 { 1 } else { 0 };
    CUM_DAYS[idx] + leap_bonus + day
}

/// Formats a given Unix timestamp (seconds since epoch, UTC) according to `strftime`-style
/// format specifiers.
pub fn vlc_strftime_at(tformat: &str, unix_secs: i64) -> String {
    if tformat.is_empty() {
        return String::new();
    }

    const WD_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const WD_LONG: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MON_SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MON_LONG: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];

    let days = unix_secs.div_euclid(86_400);
    let sec_of_day = unix_secs.rem_euclid(86_400) as u32;
    let hour = sec_of_day / 3600;
    let minute = (sec_of_day % 3600) / 60;
    let second = sec_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    let wday = (days + 4).rem_euclid(7) as usize; // 0 = Sunday
    let iso_wday = if wday == 0 { 7 } else { wday };
    let yday = day_of_year(year, month, day);
    let hour12 = match hour % 12 {
        0 => 12,
        h => h,
    };
    let am_pm_upper = if hour < 12 { "AM" } else { "PM" };
    let am_pm_lower = if hour < 12 { "am" } else { "pm" };

    let mut out = String::with_capacity(tformat.len() + 16);
    let mut chars = tformat.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let Some(mut spec) = chars.next() else {
            out.push('%');
            break;
        };
        if (spec == 'E' || spec == 'O') && chars.peek().is_some() {
            spec = chars.next().unwrap();
        }
        match spec {
            '%' => out.push('%'),
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'a' => out.push_str(WD_SHORT[wday]),
            'A' => out.push_str(WD_LONG[wday]),
            'b' | 'h' => out.push_str(MON_SHORT[(month - 1) as usize]),
            'B' => out.push_str(MON_LONG[(month - 1) as usize]),
            'C' => out.push_str(&format!("{:02}", year.div_euclid(100))),
            'd' => out.push_str(&format!("{day:02}")),
            'D' | 'x' => out.push_str(&format!("{month:02}/{day:02}/{:02}", year.rem_euclid(100))),
            'e' => out.push_str(&format!("{day:2}")),
            'F' => out.push_str(&format!("{year:04}-{month:02}-{day:02}")),
            'H' => out.push_str(&format!("{hour:02}")),
            'I' => out.push_str(&format!("{hour12:02}")),
            'j' => out.push_str(&format!("{yday:03}")),
            'k' => out.push_str(&format!("{hour:2}")),
            'l' => out.push_str(&format!("{hour12:2}")),
            'm' => out.push_str(&format!("{month:02}")),
            'M' => out.push_str(&format!("{minute:02}")),
            'p' => out.push_str(am_pm_upper),
            'P' => out.push_str(am_pm_lower),
            'r' => out.push_str(&format!("{hour12:02}:{minute:02}:{second:02} {am_pm_upper}")),
            'R' => out.push_str(&format!("{hour:02}:{minute:02}")),
            's' => out.push_str(&format!("{unix_secs}")),
            'S' => out.push_str(&format!("{second:02}")),
            'T' | 'X' => out.push_str(&format!("{hour:02}:{minute:02}:{second:02}")),
            'u' => out.push_str(&format!("{iso_wday}")),
            'U' => {
                let week = (yday + 6 - wday as u32) / 7;
                out.push_str(&format!("{week:02}"));
            }
            'W' => {
                let mon_wday = (iso_wday - 1) as u32;
                let week = (yday + 6 - mon_wday) / 7;
                out.push_str(&format!("{week:02}"));
            }
            'w' => out.push_str(&format!("{wday}")),
            'y' => out.push_str(&format!("{:02}", year.rem_euclid(100))),
            'Y' => out.push_str(&format!("{year:04}")),
            'z' => out.push_str("+0000"),
            'Z' => out.push_str("UTC"),
            'c' => out.push_str(&format!(
                "{} {} {:2} {:02}:{:02}:{:02} {:04}",
                WD_SHORT[wday],
                MON_SHORT[(month - 1) as usize],
                day,
                hour,
                minute,
                second,
                year
            )),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }
    out
}

/// Formats the current system time according to `strftime`-style format specifiers.
///
/// Mirrors `vlc_strftime` in `include/vlc_strings.h`.
pub fn vlc_strftime(tformat: &str) -> String {
    let unix_secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    vlc_strftime_at(tformat, unix_secs)
}

/// Input item metadata and playback stats consumed by `vlc_strfplayer`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcInputItem {
    pub meta: VlcMeta,
    pub name: Option<String>,
    pub uri: Option<String>,
    pub now_playing: Option<String>,
    pub title_fb_name: Option<String>,
    pub duration: VlcTick,
    pub displayed_pictures: Option<i64>,
}

/// Player state snapshot consumed by `vlc_strfplayer`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcPlayer {
    pub current_media: Option<VlcInputItem>,
    pub spu_language: Option<String>,
    pub audio_language: Option<String>,
    pub audio_bitrate: Option<u32>,
    pub audio_sample_rate: Option<u32>,
    pub chapter_idx: Option<isize>,
    pub title_idx: Option<isize>,
    pub length: VlcTick,
    pub time: VlcTick,
    pub position: Option<f32>,
    pub rate: Option<f32>,
    pub volume: Option<f32>,
}

fn write_duration(out: &mut String, duration: VlcTick) {
    let total_sec = duration / CLOCK_FREQ;
    let sec = total_sec % 60;
    let total_min = total_sec / 60;
    let min = total_min % 60;
    let hours = total_min / 60;
    out.push_str(&format!("{hours:02}:{min:02}:{sec:02}"));
}

fn lookup_meta<'a>(item: Option<&'a VlcInputItem>, keys: &[&str]) -> Option<&'a str> {
    let item = item?;
    for &key in keys {
        if let Some(val) = item.meta.get(key) {
            return Some(val);
        }
    }
    None
}

fn write_meta(out: &mut String, item: Option<&VlcInputItem>, keys: &[&str]) -> bool {
    if let Some(val) = lookup_meta(item, keys) {
        out.push_str(val);
        true
    } else {
        false
    }
}

/// Formats input and player metadata according to VLC's `$` format specifiers.
///
/// Mirrors `vlc_strfplayer` in `include/vlc_strings.h` / `src/text/strings.c`.
pub fn vlc_strfplayer(
    player: Option<&VlcPlayer>,
    item: Option<&VlcInputItem>,
    fmt: &str,
) -> String {
    let item = item.or_else(|| player.and_then(|p| p.current_media.as_ref()));
    let mut out = String::with_capacity(fmt.len());
    let mut is_format = false;
    let mut empty_if_na = false;

    for c in fmt.chars() {
        if !is_format {
            if c == '$' {
                is_format = true;
                empty_if_na = false;
                continue;
            }
            out.push(c);
            continue;
        }

        is_format = false;
        match c {
            'a' => {
                write_meta(&mut out, item, &["artist", "Artist"]);
            }
            'b' => {
                write_meta(&mut out, item, &["album", "Album"]);
            }
            'c' => {
                write_meta(&mut out, item, &["copyright", "Copyright"]);
            }
            'd' => {
                write_meta(&mut out, item, &["description", "Description"]);
            }
            'e' => {
                write_meta(&mut out, item, &["encoded_by", "EncodedBy", "encodedby"]);
            }
            'f' => {
                if let Some(pics) = item.and_then(|it| it.displayed_pictures) {
                    out.push_str(&format!("{pics}"));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'g' => {
                write_meta(&mut out, item, &["genre", "Genre"]);
            }
            'l' => {
                write_meta(&mut out, item, &["language", "Language"]);
            }
            'n' => {
                write_meta(&mut out, item, &["track_number", "TrackNumber", "tracknumber"]);
            }
            'o' => {
                write_meta(&mut out, item, &["track_total", "TrackTotal", "tracktotal"]);
            }
            'p' => {
                if let Some(np) = item.and_then(|it| it.now_playing.as_deref()) {
                    out.push_str(np);
                } else {
                    write_meta(&mut out, item, &["now_playing", "NowPlaying"]);
                }
            }
            'r' => {
                write_meta(&mut out, item, &["rating", "Rating"]);
            }
            's' => {
                if let Some(lang) = player.and_then(|p| p.spu_language.as_deref()) {
                    out.push_str(lang);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            't' => {
                write_meta(&mut out, item, &["title", "Title"]);
            }
            'u' => {
                write_meta(&mut out, item, &["url", "URL"]);
            }
            'A' => {
                write_meta(&mut out, item, &["date", "Date"]);
            }
            'B' => {
                if let Some(bitrate) = player.and_then(|p| p.audio_bitrate) {
                    out.push_str(&format!("{bitrate}"));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'C' => {
                if let Some(chapter) = player.and_then(|p| p.chapter_idx).filter(|&idx| idx != -1) {
                    out.push_str(&format!("{chapter}"));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'D' => {
                if let Some(it) = item {
                    write_duration(&mut out, it.duration);
                } else if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'F' => {
                if let Some(uri) = item.and_then(|it| it.uri.as_deref()) {
                    out.push_str(uri);
                }
            }
            'I' => {
                if let Some(title) = player.and_then(|p| p.title_idx).filter(|&idx| idx != -1) {
                    out.push_str(&format!("{title}"));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'L' => {
                if let Some(p) = player {
                    if p.length != VLC_TICK_INVALID && p.time != VLC_TICK_INVALID {
                        write_duration(&mut out, p.length - p.time);
                        continue;
                    }
                }
                if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'N' => {
                if let Some(name) = item.and_then(|it| it.name.as_deref()) {
                    out.push_str(name);
                }
            }
            'O' => {
                if let Some(lang) = player.and_then(|p| p.audio_language.as_deref()) {
                    out.push_str(lang);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'P' => {
                if let Some(pos) = player.and_then(|p| p.position).filter(|&v| v >= 0.0) {
                    out.push_str(&format!("{pos:2.1}"));
                } else if !empty_if_na {
                    out.push_str("--.-%");
                }
            }
            'R' => {
                if let Some(rate) = player.and_then(|p| p.rate) {
                    out.push_str(&format!("{rate:.3}"));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'S' => {
                if let Some(rate) = player.and_then(|p| p.audio_sample_rate) {
                    let tenths = (rate + 50) / 100;
                    out.push_str(&format!("{}.{:01}", tenths / 10, tenths % 10));
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'T' => {
                if let Some(p) = player {
                    if p.time != VLC_TICK_INVALID {
                        write_duration(&mut out, p.time);
                        continue;
                    }
                }
                if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'U' => {
                write_meta(&mut out, item, &["publisher", "Publisher"]);
            }
            'V' => {
                let vol = player.and_then(|p| p.volume).unwrap_or(0.0);
                if vol >= 0.0 {
                    out.push_str(&format!("{}", (vol * 256.0).round() as i64));
                } else if !empty_if_na {
                    out.push_str("---");
                }
            }
            '_' => out.push('\n'),
            'Z' => {
                if let Some(it) = item {
                    if let Some(np) = it
                        .now_playing
                        .as_deref()
                        .or_else(|| lookup_meta(Some(it), &["now_playing", "NowPlaying"]))
                    {
                        out.push_str(np);
                    } else {
                        let title = it
                            .title_fb_name
                            .as_deref()
                            .or_else(|| lookup_meta(Some(it), &["title", "Title"]))
                            .or(it.name.as_deref());
                        let had_artist = write_meta(&mut out, Some(it), &["artist", "Artist"]);
                        if had_artist && title.is_some() {
                            out.push_str(" - ");
                        }
                        if let Some(t) = title {
                            out.push_str(t);
                        }
                    }
                }
            }
            ' ' => {
                empty_if_na = true;
                is_format = true;
            }
            other => out.push(other),
        }
    }

    out
}

/// Applies `vlc_strftime` followed by `vlc_strfplayer`.
///
/// Mirrors `str_format` in `include/vlc_strings.h`.
pub fn str_format(player: Option<&VlcPlayer>, item: Option<&VlcInputItem>, fmt: &str) -> String {
    let s1 = vlc_strftime(fmt);
    vlc_strfplayer(player, item, &s1)
}

fn parse_u64_prefix_saturating(s: &[u8]) -> u64 {
    let mut acc: u64 = 0;
    for &b in s {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as u64);
    }
    acc
}

/// Compares two filenames using natural numerical ordering at the first differing digit
/// sequence, falling back to ASCII case-insensitive comparison otherwise.
///
/// Mirrors `vlc_filenamecmp` in `include/vlc_strings.h` / `src/text/strings.c`.
pub fn vlc_filenamecmp(a: &str, b: &str) -> i32 {
    let ba = a.as_bytes();
    let bb = b.as_bytes();
    let min_len = ba.len().min(bb.len());
    let mut i = 0;
    while i < min_len && ba[i] == bb[i] {
        i += 1;
    }

    if i == ba.len() && i == bb.len() {
        return 0;
    }

    let ca = ba.get(i).copied();
    let cb = bb.get(i).copied();
    match (ca, cb) {
        (Some(da), Some(db)) if da.is_ascii_digit() && db.is_ascii_digit() => {
            let ua = parse_u64_prefix_saturating(&ba[i..]);
            let ub = parse_u64_prefix_saturating(&bb[i..]);
            if ua == ub {
                vlc_ascii_strcasecmp(a, b)
            } else if ua > ub {
                1
            } else {
                -1
            }
        }
        _ => vlc_ascii_strcasecmp(a, b),
    }
}

/// Sanitizes a single filename component by replacing `.` / `..`, control characters,
/// forbidden path/Windows characters (`/:\\*"?|<>`), and leading/trailing spaces with `_`.
///
/// Do not pass full paths with directory separators to this function.
/// Mirrors `filename_sanitize` in `include/vlc_strings.h` / `src/text/strings.c`.
pub fn filename_sanitize(name: &str) -> String {
    if name == "." {
        return "_".to_string();
    }
    if name == ".." {
        return "__".to_string();
    }

    let mut chars: Vec<char> = name.chars().collect();
    let mut start = 0;
    while start < chars.len() && chars[start] == ' ' {
        chars[start] = '_';
        start += 1;
    }

    for ch in chars[start..].iter_mut() {
        let code = *ch as u32;
        if code < 32 || matches!(*ch, '/' | ':' | '\\' | '*' | '"' | '?' | '|' | '<' | '>') {
            *ch = '_';
        }
    }

    let mut end = chars.len();
    while end > start {
        end -= 1;
        if chars[end] != ' ' {
            break;
        }
        chars[end] = '_';
    }

    chars.into_iter().collect()
}

/// Sanitizes a filename component in place.
pub fn filename_sanitize_in_place(name: &mut String) {
    let sanitized = filename_sanitize(name);
    *name = sanitized;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_case_helpers() {
        assert_eq!(vlc_ascii_toupper(b'a'), b'A');
        assert_eq!(vlc_ascii_toupper(b'Z'), b'Z');
        assert_eq!(vlc_ascii_tolower(b'M'), b'm');
        assert_eq!(vlc_ascii_tolower(b'5'), b'5');

        assert_eq!(vlc_ascii_strcasecmp("VLC_Media", "vlc_media"), 0);
        assert!(vlc_ascii_strcasecmp("abc", "abd") < 0);
        assert!(vlc_ascii_strcasecmp("abcd", "abc") > 0);
        assert_eq!(vlc_ascii_strncasecmp("MediaStrike", "media_other", 5), 0);
        assert_eq!(vlc_ascii_strncasecmp("abc", "xyz", 0), 0);
    }

    #[test]
    fn xml_encode_and_decode() {
        let raw = "5 < 6 & \"hi\" 'you' > 1\t\n\x07\u{0080}";
        let encoded = vlc_xml_encode(raw);
        assert_eq!(encoded, "5 &lt; 6 &amp; &quot;hi&quot; &#39;you&#39; &gt; 1\t\n&#128;");
        assert_eq!(vlc_xml_decode(&encoded), "5 < 6 & \"hi\" 'you' > 1\t\n\u{0080}");

        let entities = "&lt;div&gt;&copy;&nbsp;&#65;&#x42;&#0;&unknown;&apos;&lt;/div&gt;";
        assert_eq!(vlc_xml_decode(entities), "<div>©\u{00A0}AB&unknown;'</div>");
        assert!(vlc_xml_encode_bytes(&[0xff, 0xfe]).is_err());
    }

    #[test]
    fn hex_and_base64_roundtrip() {
        assert_eq!(vlc_hex_encode_binary(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
        assert_eq!(vlc_b64_encode("foobar"), "Zm9vYmFy");
        assert_eq!(vlc_b64_encode("foob"), "Zm9vYg==");
        assert_eq!(vlc_b64_decode("Zm9vYmFy").unwrap(), "foobar");
        assert_eq!(vlc_b64_decode_binary("Zm9vYg=="), b"foob");

        let mut buf = [0u8; 2];
        let written = vlc_b64_decode_binary_to_buffer(&mut buf, "Zm9vYmFy");
        assert_eq!(written, 2);
        assert_eq!(&buf, b"fo");
    }

    #[test]
    fn strftime_and_strfplayer_formatting() {
        assert_eq!(vlc_strftime_at("", 0), "");
        assert_eq!(
            vlc_strftime_at("%Y-%m-%d %H:%M:%S %a %Z %%", 1_700_000_000),
            "2023-11-14 22:13:20 Tue UTC %"
        );

        let mut meta = VlcMeta::new();
        meta.set("artist", "VideoLAN");
        meta.set("title", "Big Buck Bunny");
        let item = VlcInputItem {
            meta,
            duration: vlc_tick_from_sec(3661),
            ..Default::default()
        };
        let player = VlcPlayer {
            audio_sample_rate: Some(44_100),
            length: vlc_tick_from_sec(120),
            time: vlc_tick_from_sec(45),
            volume: Some(0.5),
            ..Default::default()
        };
        let formatted = vlc_strfplayer(Some(&player), Some(&item), "$Z ($D / $L / $S kHz / $V / $C/$ C)");
        assert_eq!(formatted, "VideoLAN - Big Buck Bunny (01:01:01 / 00:01:15 / 44.1 kHz / 128 / -/)");
        assert_eq!(vlc_strfplayer(None, None, "$ T|$T|$ s"), "|--:--:--|");
    }

    #[test]
    fn filename_cmp_and_sanitize() {
        assert!(vlc_filenamecmp("track2.ogg", "track10.ogg") < 0);
        assert!(vlc_filenamecmp("track012.ogg", "track12.ogg") < 0);
        assert_eq!(vlc_filenamecmp("Audio.MP3", "audio.mp3"), 0);

        assert_eq!(filename_sanitize("."), "_");
        assert_eq!(filename_sanitize(".."), "__");
        assert_eq!(filename_sanitize("  my:file*/name?\x01  "), "__my_file__name____");
        assert_eq!(filename_sanitize("clean name.mkv"), "clean name.mkv");
    }
}
