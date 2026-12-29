//! Pure-Rust port of `videolan/vlc` `src/text/strings.c`.
//!
//! Upstream provenance:
//! - File: `src/text/strings.c` (VLC string utilities: XML entity encode/decode,
//!   hex/base64 encoding and decoding, `vlc_strftime`, `vlc_strfplayer`,
//!   `vlc_filenamecmp`, and `filename_sanitize`).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Single XML/HTML character entity mapping from `src/text/strings.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XmlEntity {
    pub entity: &'static str,
    pub ch: &'static str,
}

/// Alphabetically sorted table of well-known XML/HTML entities (`xml_entities[]`).
pub const XML_ENTITIES: &[XmlEntity] = &[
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

/// Decodes XML/HTML character references (`&#DDD;`, `&#xHHHH;`, and named entities)
/// in `value`, returning the decoded UTF-8 string.
pub fn vlc_xml_decode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'#' {
                let (radix, num_start) = if i + 2 < bytes.len() && bytes[i + 2] == b'x' {
                    (16u32, i + 3)
                } else {
                    (10u32, i + 2)
                };

                let mut end = num_start;
                while end < bytes.len() {
                    let b = bytes[end];
                    let is_digit = if radix == 16 {
                        b.is_ascii_hexdigit()
                    } else {
                        b.is_ascii_digit()
                    };
                    if !is_digit {
                        break;
                    }
                    end += 1;
                }

                if end < bytes.len() && bytes[end] == b';' {
                    let digits = &value[num_start..end];
                    let cp = if digits.is_empty() {
                        0u32
                    } else {
                        u32::from_str_radix(digits, radix).unwrap_or(u32::MAX)
                    };
                    i = end + 1;
                    if cp != 0 {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                    continue;
                }
                out.push('&');
                i += 1;
                continue;
            }

            let rest_bytes = &bytes[i + 1..];
            if let Ok(idx) = XML_ENTITIES.binary_search_by(|ent| {
                let eb = ent.entity.as_bytes();
                let len = eb.len().min(rest_bytes.len());
                eb.cmp(&rest_bytes[..len])
            }) {
                let ent = &XML_ENTITIES[idx];
                out.push_str(ent.ch);
                i += 1 + ent.entity.len();
                continue;
            }

            out.push('&');
            i += 1;
        } else {
            // Safety: `i` is always on a UTF-8 char boundary because '&' and entities are ASCII.
            let ch = value[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    out
}

/// Decodes XML/HTML character references in place on a `String`.
pub fn vlc_xml_decode_in_place(value: &mut String) {
    *value = vlc_xml_decode(value);
}

/// XML-encodes a UTF-8 string, matching `vlc_xml_encode`:
/// - Escapes `"`, `&`, `'`, `<`, `>`
/// - Drops C0 control characters (< 32) except `\t` (9), `\n` (10), and `\r` (13)
/// - Encodes C1 control characters (`128..160`) as `&#<cp>;` except NEL (133)
pub fn vlc_xml_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let cp = ch as u32;
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => out.push(ch),
            _ if cp < 32 => {}
            _ if (128..160).contains(&cp) => {
                let _ = write!(out, "&#{cp};");
            }
            _ => out.push(ch),
        }
    }
    out
}

/// XML-encodes raw bytes as UTF-8, returning `VlcError::InvalidArg` on invalid UTF-8 (`EILSEQ`).
pub fn vlc_xml_encode_bytes(bytes: &[u8]) -> VlcResult<String> {
    let s = std::str::from_utf8(bytes)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 sequence: {e}")))?;
    Ok(vlc_xml_encode(s))
}

/// Encodes binary bytes into lowercase hexadecimal (`vlc_hex_encode_binary`).
pub fn vlc_hex_encode_binary(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(input.len() * 2);
    for &b in input {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Encodes binary data into standard Base64 (`vlc_b64_encode_binary`).
pub fn vlc_b64_encode_binary(src: &[u8]) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(src.len().div_ceil(3) * 4);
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

/// Encodes a UTF-8 string into standard Base64 (`vlc_b64_encode`).
pub fn vlc_b64_encode(src: &str) -> String {
    vlc_b64_encode_binary(src.as_bytes())
}

const B64_DECODE_TABLE: [i8; 256] = [
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 00-0F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 10-1F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 62, -1, -1, -1, 63, // 20-2F
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, -1, -1, -1, -1, -1, -1, // 30-3F
    -1,  0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, // 40-4F
    15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, -1, -1, -1, -1, -1, // 50-5F
    -1, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, // 60-6F
    41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, -1, -1, -1, -1, -1, // 70-7F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 80-8F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 90-9F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // A0-AF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // B0-BF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // C0-CF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // D0-DF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // E0-EF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // F0-FF
];

/// Decodes Base64 bytes from `src` into `dst`, returning the number of bytes written.
///
/// Mirrors `vlc_b64_decode_binary_to_buffer`: stops at the first non-Base64 character
/// (such as `'='`) or when `dst` is full.
pub fn vlc_b64_decode_binary_to_buffer(dst: &mut [u8], src: &[u8]) -> usize {
    let mut out_len = 0usize;
    let mut prev: u8 = 0;
    let mut shift: u32 = 0;

    for &b in src {
        if out_len >= dst.len() {
            break;
        }
        let cur = B64_DECODE_TABLE[b as usize];
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            dst[out_len] = (prev << shift) | (cur_u8 >> (6 - shift));
            out_len += 1;
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }

    out_len
}

/// Decodes a Base64 string into binary bytes (`vlc_b64_decode_binary`).
pub fn vlc_b64_decode_binary(src: &str) -> Vec<u8> {
    let mut buf = vec![0u8; src.len()];
    let written = vlc_b64_decode_binary_to_buffer(&mut buf, src.as_bytes());
    buf.truncate(written);
    buf
}

/// Decodes a Base64 string into a UTF-8 `String` (`vlc_b64_decode`).
pub fn vlc_b64_decode(src: &str) -> String {
    let bytes = vlc_b64_decode_binary(src);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Broken-down calendar time used by `vlc_strftime_tm` / `vlc_strftime`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcTm {
    pub year: i32,
    pub month: u8,     // 1..=12
    pub mday: u8,      // 1..=31
    pub hour: u8,      // 0..=23
    pub min: u8,       // 0..=59
    pub sec: u8,       // 0..=59
    pub wday: u8,      // 0=Sunday..=6=Saturday
    pub yday: u16,     // 0..=365
    pub unix_secs: i64,
    pub utc_offset_secs: i32,
}

impl VlcTm {
    /// Builds a UTC `VlcTm` from Unix epoch seconds using Howard Hinnant's civil calendar math.
    pub fn from_unix_utc(unix_secs: i64) -> Self {
        Self::from_unix_with_offset(unix_secs, 0)
    }

    /// Builds a `VlcTm` from Unix epoch seconds and a fixed UTC offset in seconds.
    pub fn from_unix_with_offset(unix_secs: i64, utc_offset_secs: i32) -> Self {
        let shifted = unix_secs.saturating_add(utc_offset_secs as i64);
        let days = shifted.div_euclid(86_400);
        let secs_of_day = shifted.rem_euclid(86_400) as u32;

        let hour = (secs_of_day / 3_600) as u8;
        let min = ((secs_of_day % 3_600) / 60) as u8;
        let sec = (secs_of_day % 60) as u8;

        // 1970-01-01 was a Thursday (wday = 4).
        let wday = (days + 4).rem_euclid(7) as u8;

        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u32;
        let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        let year = (y + if m <= 2 { 1 } else { 0 }) as i32;

        let yday = day_of_year(year, m, d);

        Self {
            year,
            month: m,
            mday: d,
            hour,
            min,
            sec,
            wday,
            yday,
            unix_secs,
            utc_offset_secs,
        }
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn day_of_year(year: i32, month: u8, mday: u8) -> u16 {
    const CUM_DAYS: [u16; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let idx = (month.clamp(1, 12) - 1) as usize;
    let leap = if month > 2 && is_leap_year(year) { 1 } else { 0 };
    CUM_DAYS[idx] + leap + (mday as u16 - 1)
}

fn iso_week_and_year(tm: &VlcTm) -> (i32, u8) {
    // ISO weekday: Monday = 1 .. Sunday = 7
    let iso_wday = if tm.wday == 0 { 7 } else { tm.wday } as i32;
    let yday = tm.yday as i32; // 0-based
    let mut iso_year = tm.year;
    // Thursday of the current week determines the ISO year.
    let thu_yday = yday + (4 - iso_wday);
    let days_in_year = if is_leap_year(tm.year) { 366 } else { 365 };

    let adj_yday = if thu_yday < 0 {
        iso_year -= 1;
        let prev_days = if is_leap_year(iso_year) { 366 } else { 365 };
        thu_yday + prev_days
    } else if thu_yday >= days_in_year {
        iso_year += 1;
        thu_yday - days_in_year
    } else {
        thu_yday
    };

    let week = (adj_yday / 7) + 1;
    (iso_year, week as u8)
}

/// Formats `tm` according to a POSIX `strftime`-style format string.
pub fn vlc_strftime_tm(tformat: &str, tm: &VlcTm) -> String {
    if tformat.is_empty() {
        return String::new();
    }

    const WDAY_ABBR: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const WDAY_FULL: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MON_ABBR: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MON_FULL: [&str; 12] = [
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

    let mut out = String::with_capacity(tformat.len() + 32);
    let mut chars = tformat.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }

        let mut spec = match chars.next() {
            Some(s) => s,
            None => {
                out.push('%');
                break;
            }
        };

        if (spec == 'E' || spec == 'O') && chars.peek().is_some() {
            spec = chars.next().unwrap();
        }

        let wday_idx = (tm.wday as usize).min(6);
        let mon_idx = (tm.month.saturating_sub(1) as usize).min(11);
        let hour12 = match tm.hour % 12 {
            0 => 12,
            h => h,
        };

        match spec {
            'a' => out.push_str(WDAY_ABBR[wday_idx]),
            'A' => out.push_str(WDAY_FULL[wday_idx]),
            'b' | 'h' => out.push_str(MON_ABBR[mon_idx]),
            'B' => out.push_str(MON_FULL[mon_idx]),
            'c' => {
                let _ = write!(
                    out,
                    "{} {} {:2} {:02}:{:02}:{:02} {}",
                    WDAY_ABBR[wday_idx],
                    MON_ABBR[mon_idx],
                    tm.mday,
                    tm.hour,
                    tm.min,
                    tm.sec,
                    tm.year
                );
            }
            'C' => {
                let _ = write!(out, "{:02}", tm.year.div_euclid(100));
            }
            'd' => {
                let _ = write!(out, "{:02}", tm.mday);
            }
            'D' | 'x' => {
                let _ = write!(
                    out,
                    "{:02}/{:02}/{:02}",
                    tm.month,
                    tm.mday,
                    tm.year.rem_euclid(100)
                );
            }
            'e' => {
                let _ = write!(out, "{:2}", tm.mday);
            }
            'F' => {
                let _ = write!(out, "{:04}-{:02}-{:02}", tm.year, tm.month, tm.mday);
            }
            'g' => {
                let (iso_y, _) = iso_week_and_year(tm);
                let _ = write!(out, "{:02}", iso_y.rem_euclid(100));
            }
            'G' => {
                let (iso_y, _) = iso_week_and_year(tm);
                let _ = write!(out, "{:04}", iso_y);
            }
            'H' => {
                let _ = write!(out, "{:02}", tm.hour);
            }
            'I' => {
                let _ = write!(out, "{:02}", hour12);
            }
            'j' => {
                let _ = write!(out, "{:03}", tm.yday + 1);
            }
            'k' => {
                let _ = write!(out, "{:2}", tm.hour);
            }
            'l' => {
                let _ = write!(out, "{:2}", hour12);
            }
            'm' => {
                let _ = write!(out, "{:02}", tm.month);
            }
            'M' => {
                let _ = write!(out, "{:02}", tm.min);
            }
            'n' => out.push('\n'),
            'p' => out.push_str(if tm.hour < 12 { "AM" } else { "PM" }),
            'P' => out.push_str(if tm.hour < 12 { "am" } else { "pm" }),
            'r' => {
                let ampm = if tm.hour < 12 { "AM" } else { "PM" };
                let _ = write!(out, "{:02}:{:02}:{:02} {}", hour12, tm.min, tm.sec, ampm);
            }
            'R' => {
                let _ = write!(out, "{:02}:{:02}", tm.hour, tm.min);
            }
            's' => {
                let _ = write!(out, "{}", tm.unix_secs);
            }
            'S' => {
                let _ = write!(out, "{:02}", tm.sec);
            }
            't' => out.push('\t'),
            'T' | 'X' => {
                let _ = write!(out, "{:02}:{:02}:{:02}", tm.hour, tm.min, tm.sec);
            }
            'u' => {
                let iso_wday = if tm.wday == 0 { 7 } else { tm.wday };
                let _ = write!(out, "{iso_wday}");
            }
            'U' => {
                let week = (tm.yday as i32 + 7 - tm.wday as i32) / 7;
                let _ = write!(out, "{week:02}");
            }
            'V' => {
                let (_, week) = iso_week_and_year(tm);
                let _ = write!(out, "{week:02}");
            }
            'w' => {
                let _ = write!(out, "{}", tm.wday);
            }
            'W' => {
                let mon_wday = if tm.wday == 0 { 6 } else { tm.wday - 1 };
                let week = (tm.yday as i32 + 7 - mon_wday as i32) / 7;
                let _ = write!(out, "{week:02}");
            }
            'y' => {
                let _ = write!(out, "{:02}", tm.year.rem_euclid(100));
            }
            'Y' => {
                let _ = write!(out, "{:04}", tm.year);
            }
            'z' => {
                let sign = if tm.utc_offset_secs < 0 { '-' } else { '+' };
                let abs_secs = tm.utc_offset_secs.unsigned_abs();
                let hh = abs_secs / 3600;
                let mm = (abs_secs % 3600) / 60;
                let _ = write!(out, "{sign}{hh:02}{mm:02}");
            }
            'Z' => out.push_str(if tm.utc_offset_secs == 0 { "UTC" } else { "LOCAL" }),
            '%' => out.push('%'),
            other => {
                out.push('%');
                out.push(other);
            }
        }
    }

    out
}

/// Formats the current system time using `tformat` (`vlc_strftime`).
pub fn vlc_strftime(tformat: &str) -> String {
    if tformat.is_empty() {
        return String::new();
    }
    let unix_secs = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    let tm = VlcTm::from_unix_utc(unix_secs);
    vlc_strftime_tm(tformat, &tm)
}

/// Metadata field identifiers corresponding to `vlc_meta_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMetaType {
    Title,
    Artist,
    Genre,
    Copyright,
    Album,
    TrackNumber,
    Description,
    Rating,
    Date,
    Setting,
    Url,
    Language,
    NowPlaying,
    Publisher,
    EncodedBy,
    ArtworkUrl,
    TrackId,
    TrackTotal,
    Director,
    Season,
    Episode,
    ShowName,
    Actors,
    AlbumArtist,
    DiscNumber,
    DiscTotal,
    EsNowPlaying,
}

impl VlcMetaType {
    /// Returns the canonical key string used inside `VlcMeta`.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "TrackNumber",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying => "NowPlaying",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "EncodedBy",
            Self::ArtworkUrl => "ArtworkURL",
            Self::TrackId => "TrackID",
            Self::TrackTotal => "TrackTotal",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "ShowName",
            Self::Actors => "Actors",
            Self::AlbumArtist => "AlbumArtist",
            Self::DiscNumber => "DiscNumber",
            Self::DiscTotal => "DiscTotal",
            Self::EsNowPlaying => "ESNowPlaying",
        }
    }
}

/// Minimal `input_stats_t` subset needed by `vlc_strfplayer`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct InputItemStats {
    pub displayed_pictures: i64,
}

/// Minimal `input_item_t` model for `vlc_strfplayer`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputItem {
    pub name: Option<String>,
    pub uri: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub stats: Option<InputItemStats>,
}

impl InputItem {
    pub fn get_meta(&self, kind: VlcMetaType) -> Option<&str> {
        self.meta.get(kind.as_key())
    }

    pub fn set_meta(&mut self, kind: VlcMetaType, value: impl Into<String>) {
        self.meta.set(kind.as_key(), value);
    }

    /// Mirrors `input_item_GetNowPlayingFb`.
    pub fn get_now_playing_fb(&self) -> Option<&str> {
        self.get_meta(VlcMetaType::NowPlaying)
            .or_else(|| self.get_meta(VlcMetaType::EsNowPlaying))
    }

    /// Mirrors `input_item_GetTitleFbName`.
    pub fn get_title_fb_name(&self) -> Option<&str> {
        self.get_meta(VlcMetaType::Title)
            .or(self.name.as_deref())
    }
}

/// Audio track properties read by `vlc_strfplayer` (`$B`, `$S`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct PlayerAudioTrack {
    pub bitrate: u32,
    pub sample_rate: u32,
}

/// Minimal `vlc_player_t` snapshot for `vlc_strfplayer`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerState {
    pub current_media: Option<InputItem>,
    pub category_languages: HashMap<EsCategory, String>,
    pub selected_audio_track: Option<PlayerAudioTrack>,
    pub selected_chapter_idx: Option<usize>,
    pub selected_title_idx: Option<usize>,
    pub length: VlcTick,
    pub time: VlcTick,
    pub position: Option<f32>,
    pub rate: f32,
    pub volume: Option<f32>,
}

impl Default for VlcPlayerState {
    fn default() -> Self {
        Self {
            current_media: None,
            category_languages: HashMap::new(),
            selected_audio_track: None,
            selected_chapter_idx: None,
            selected_title_idx: None,
            length: VLC_TICK_INVALID,
            time: VLC_TICK_INVALID,
            position: None,
            rate: 1.0,
            volume: None,
        }
    }
}

fn write_duration(out: &mut String, duration: VlcTick) {
    let total_secs = duration / CLOCK_FREQ;
    let sec = total_secs % 60;
    let quot = total_secs / 60;
    let min = quot % 60;
    let hour = quot / 60;
    let _ = write!(out, "{hour:02}:{min:02}:{sec:02}");
}

fn write_meta(out: &mut String, item: Option<&InputItem>, kind: VlcMetaType) -> bool {
    if let Some(val) = item.and_then(|it| it.get_meta(kind)) {
        out.push_str(val);
        true
    } else {
        false
    }
}

/// Formats a string with player and media metadata placeholders (`vlc_strfplayer`).
///
/// Supported placeholders:
/// - `$a`: artist, `$b`: album, `$c`: copyright, `$d`: description, `$e`: encoded-by
/// - `$f`: displayed pictures, `$g`: genre, `$l`: language, `$n`: track number,
///   `$o`: track total, `$p`: now playing, `$r`: rating, `$s`: subtitle language,
///   `$t`: title, `$u`: URL
/// - `$A`: date, `$B`: audio bitrate, `$C`: chapter index, `$D`: duration,
///   `$F`: URI, `$I`: title index, `$L`: remaining time, `$N`: name,
///   `$O`: audio language, `$P`: position, `$R`: rate, `$S`: audio sample rate (kHz),
///   `$T`: elapsed time, `$U`: publisher, `$V`: volume (`round(vol * 256)`),
///   `$_`: newline, `$Z`: now playing or `Artist - Title` fallback
/// - `$ <spec>`: omit fallback placeholder when unavailable (`b_empty_if_na`)
pub fn vlc_strfplayer(
    player: Option<&VlcPlayerState>,
    item: Option<&InputItem>,
    format: &str,
) -> String {
    let item = item.or_else(|| player.and_then(|p| p.current_media.as_ref()));
    let mut out = String::with_capacity(format.len());
    let mut is_format = false;
    let mut empty_if_na = false;

    for c in format.chars() {
        if !is_format {
            if c == '$' {
                is_format = true;
                empty_if_na = false;
            } else {
                out.push(c);
            }
            continue;
        }

        is_format = false;

        match c {
            'a' => {
                write_meta(&mut out, item, VlcMetaType::Artist);
            }
            'b' => {
                write_meta(&mut out, item, VlcMetaType::Album);
            }
            'c' => {
                write_meta(&mut out, item, VlcMetaType::Copyright);
            }
            'd' => {
                write_meta(&mut out, item, VlcMetaType::Description);
            }
            'e' => {
                write_meta(&mut out, item, VlcMetaType::EncodedBy);
            }
            'f' => {
                if let Some(stats) = item.and_then(|it| it.stats) {
                    let _ = write!(out, "{}", stats.displayed_pictures);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'g' => {
                write_meta(&mut out, item, VlcMetaType::Genre);
            }
            'l' => {
                write_meta(&mut out, item, VlcMetaType::Language);
            }
            'n' => {
                write_meta(&mut out, item, VlcMetaType::TrackNumber);
            }
            'o' => {
                write_meta(&mut out, item, VlcMetaType::TrackTotal);
            }
            'p' => {
                if let Some(val) = item.and_then(InputItem::get_now_playing_fb) {
                    out.push_str(val);
                }
            }
            'r' => {
                write_meta(&mut out, item, VlcMetaType::Rating);
            }
            's' => {
                if let Some(lang) = player.and_then(|p| p.category_languages.get(&EsCategory::Spu)) {
                    out.push_str(lang);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            't' => {
                write_meta(&mut out, item, VlcMetaType::Title);
            }
            'u' => {
                write_meta(&mut out, item, VlcMetaType::Url);
            }
            'A' => {
                write_meta(&mut out, item, VlcMetaType::Date);
            }
            'B' => {
                if let Some(track) = player.and_then(|p| p.selected_audio_track) {
                    let _ = write!(out, "{}", track.bitrate);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'C' => {
                if let Some(chapter) = player.and_then(|p| p.selected_chapter_idx) {
                    let _ = write!(out, "{chapter}");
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
                if let Some(title) = player.and_then(|p| p.selected_title_idx) {
                    let _ = write!(out, "{title}");
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'L' => {
                if let Some(p) =
                    player.filter(|p| p.length != VLC_TICK_INVALID && p.time != VLC_TICK_INVALID)
                {
                    write_duration(&mut out, p.length - p.time);
                } else if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'N' => {
                if let Some(name) = item.and_then(|it| it.name.as_deref()) {
                    out.push_str(name);
                }
            }
            'O' => {
                if let Some(lang) =
                    player.and_then(|p| p.category_languages.get(&EsCategory::Audio))
                {
                    out.push_str(lang);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'P' => {
                if let Some(pos) = player.and_then(|p| p.position).filter(|&p| p >= 0.0) {
                    let _ = write!(out, "{pos:2.1}");
                } else if !empty_if_na {
                    out.push_str("--.-%");
                }
            }
            'R' => {
                if let Some(p) = player {
                    let _ = write!(out, "{:.3}", p.rate);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'S' => {
                if let Some(track) = player.and_then(|p| p.selected_audio_track) {
                    let tenths = (track.sample_rate.saturating_add(50)) / 100;
                    let _ = write!(out, "{}.{:01}", tenths / 10, tenths % 10);
                } else if !empty_if_na {
                    out.push('-');
                }
            }
            'T' => {
                if let Some(p) = player.filter(|p| p.time != VLC_TICK_INVALID) {
                    write_duration(&mut out, p.time);
                } else if !empty_if_na {
                    out.push_str("--:--:--");
                }
            }
            'U' => {
                write_meta(&mut out, item, VlcMetaType::Publisher);
            }
            'V' => {
                let vol = player.and_then(|p| p.volume).unwrap_or(0.0);
                if vol >= 0.0 {
                    let _ = write!(out, "{}", (vol * 256.0_f32).round() as i64);
                } else if !empty_if_na {
                    out.push_str("---");
                }
            }
            '_' => out.push('\n'),
            'Z' => {
                if let Some(it) = item {
                    if let Some(np) = it.get_now_playing_fb() {
                        out.push_str(np);
                    } else {
                        let title = it.get_title_fb_name();
                        let has_artist = write_meta(&mut out, Some(it), VlcMetaType::Artist);
                        if has_artist && title.is_some() {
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

fn strcasecmp_ascii(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

fn parse_leading_u64(bytes: &[u8]) -> u64 {
    let mut val = 0u64;
    for &b in bytes {
        if !b.is_ascii_digit() {
            break;
        }
        val = val.saturating_mul(10).saturating_add((b - b'0') as u64);
    }
    val
}

/// Natural filename comparison (`vlc_filenamecmp`).
///
/// Compares strings alphabetically (case-insensitive collation fallback) unless
/// the first mismatching characters are both ASCII digits, in which case it
/// compares the numeric values starting at that offset (falling back to
/// collation if the parsed numbers are equal, e.g. `"012"` vs `"12"`).
pub fn vlc_filenamecmp(a: &str, b: &str) -> Ordering {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let min_len = ab.len().min(bb.len());

    let mut i = 0;
    while i < min_len && ab[i] == bb[i] {
        i += 1;
    }

    if i == ab.len() && i == bb.len() {
        return Ordering::Equal;
    }

    let ca = ab.get(i).copied();
    let cb = bb.get(i).copied();
    match (ca, cb) {
        (Some(da), Some(db)) if da.is_ascii_digit() && db.is_ascii_digit() => {
            let ua = parse_leading_u64(&ab[i..]);
            let ub = parse_leading_u64(&bb[i..]);
            if ua == ub {
                strcasecmp_ascii(a, b)
            } else {
                ua.cmp(&ub)
            }
        }
        _ => strcasecmp_ascii(a, b),
    }
}

/// Sanitizes a single filename component (`filename_sanitize`).
///
/// Replaces `"."` / `".."` with `"_"` / `"__"`, leading/trailing spaces with `'_'`,
/// control characters `< 32` with `'_'`, and forbidden characters
/// (`/:\\*\"?|<>`) with `'_'`.
pub fn filename_sanitize(name: &str) -> String {
    if name == "." {
        return "_".to_string();
    }
    if name == ".." {
        return "__".to_string();
    }

    let mut chars: Vec<char> = name.chars().collect();

    // Leading spaces -> '_'
    let mut start = 0usize;
    while start < chars.len() && chars[start] == ' ' {
        chars[start] = '_';
        start += 1;
    }

    // Forbidden characters and ASCII control characters (< 32) -> '_'
    for ch in &mut chars[start..] {
        let code = *ch as u32;
        if code < 32 || matches!(*ch, '/' | ':' | '\\' | '*' | '"' | '?' | '|' | '<' | '>') {
            *ch = '_';
        }
    }

    // Trailing spaces -> '_'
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

/// Sanitizes raw bytes into a valid UTF-8 filename (`EnsureUTF8` + `filename_sanitize`).
pub fn filename_sanitize_bytes(bytes: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(bytes);
    // C's EnsureUTF8 replaces invalid UTF-8 bytes with '?', which filename_sanitize maps to '_'.
    let normalized: String = lossy
        .chars()
        .map(|c| if c == '\u{FFFD}' { '?' } else { c })
        .collect();
    filename_sanitize(&normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_decode_and_encode_roundtrip() {
        assert_eq!(
            vlc_xml_decode("Tom &amp; Jerry &lt;2025&gt; &#65; &#x42; &nbsp; &#0; &unknown;"),
            "Tom & Jerry <2025> A B \u{00A0}  &unknown;"
        );
        assert_eq!(
            vlc_xml_encode("a&b<c>\"d\"'e'\t\n\r\x01\u{0080}\u{0085}"),
            "a&amp;b&lt;c&gt;&quot;d&quot;&#39;e&#39;\t\n\r&#128;\u{0085}"
        );
    }

    #[test]
    fn hex_and_base64_roundtrip() {
        assert_eq!(vlc_hex_encode_binary(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
        assert_eq!(vlc_b64_encode("Man"), "TWFu");
        assert_eq!(vlc_b64_encode("Ma"), "TWE=");
        assert_eq!(vlc_b64_encode("M"), "TQ==");
        assert_eq!(vlc_b64_decode("TWFu"), "Man");
        assert_eq!(vlc_b64_decode("TWE="), "Ma");
        assert_eq!(vlc_b64_decode("TQ=="), "M");
        assert_eq!(vlc_b64_decode_binary("AQIDBA=="), vec![1, 2, 3, 4]);
    }

    #[test]
    fn strfplayer_placeholders_and_fallbacks() {
        let mut item = InputItem {
            name: Some("fallback.mkv".to_string()),
            uri: Some("file:///media/video.mkv".to_string()),
            duration: vlc_tick_from_sec(3661),
            stats: Some(InputItemStats {
                displayed_pictures: 42,
            }),
            ..Default::default()
        };
        item.set_meta(VlcMetaType::Artist, "VLC");
        item.set_meta(VlcMetaType::Title, "Demo");

        let mut player = VlcPlayerState {
            current_media: Some(item.clone()),
            selected_audio_track: Some(PlayerAudioTrack {
                bitrate: 320_000,
                sample_rate: 44_100,
            }),
            selected_chapter_idx: Some(2),
            selected_title_idx: Some(1),
            length: vlc_tick_from_sec(100),
            time: vlc_tick_from_sec(25),
            position: Some(25.0),
            rate: 1.5,
            volume: Some(0.5),
            ..Default::default()
        };
        player
            .category_languages
            .insert(EsCategory::Audio, "eng".to_string());

        assert_eq!(
            vlc_strfplayer(Some(&player), None, "$Z ($D) [$T/$L] $Bbps $SkHz $O/$s $V $R"),
            "VLC - Demo (01:01:01) [00:00:25/00:01:15] 320000bps 44.1kHz eng/- 128 1.500"
        );
        assert_eq!(vlc_strfplayer(None, None, "$D|$ s|$T"), "--:--:--||--:--:--");
    }

    #[test]
    fn filename_cmp_and_sanitize() {
        assert_eq!(vlc_filenamecmp("track2.mp3", "track10.mp3"), Ordering::Less);
        assert_eq!(vlc_filenamecmp("track012.mp3", "track12.mp3"), Ordering::Less);
        assert_eq!(vlc_filenamecmp("Alpha", "alpha"), Ordering::Equal);

        assert_eq!(filename_sanitize("."), "_");
        assert_eq!(filename_sanitize(".."), "__");
        assert_eq!(
            filename_sanitize("  my:bad/file*name?\x07  "),
            "__my_bad_file_name____"
        );
    }

    #[test]
    fn strftime_tm_formatting() {
        // 2024-02-29 13:05:09 UTC (leap day, Thursday)
        let tm = VlcTm::from_unix_utc(1_709_211_909);
        assert_eq!(
            vlc_strftime_tm("%Y-%m-%d %H:%M:%S %a %b %j %V", &tm),
            "2024-02-29 13:05:09 Thu Feb 060 09"
        );
        assert_eq!(vlc_strftime(""), "");
    }
}
