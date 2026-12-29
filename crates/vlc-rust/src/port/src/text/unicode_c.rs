//! Pure-Rust port of `videolan/vlc` `src/text/unicode.c`:
//! Unicode / UTF-8 <-> locale and charset conversion utilities.
//!
//! Upstream provenance: `src/text/unicode.c` (LGPL-2.1-or-later / GPL-2.0-or-later),
//! originally authored by Rémi Denis-Courmont and VLC authors.

use std::fmt;
use std::io::Write;

use crate::prelude::*;

/// Supported character encodings for [`from_charset`] and [`to_charset`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Charset {
    Utf8,
    Ascii,
    Iso8859_1,
    Iso8859_15,
    Windows1252,
    Utf16,
    Utf16Le,
    Utf16Be,
    Utf32,
    Utf32Le,
    Utf32Be,
}

impl Charset {
    /// Parses a charset name (case-insensitive, ignoring `-`, `_`, and spaces).
    pub fn parse(name: &str) -> VlcResult<Self> {
        let norm: String = name
            .chars()
            .filter(|c| !matches!(c, '-' | '_' | ' '))
            .map(|c| c.to_ascii_uppercase())
            .collect();

        match norm.as_str() {
            "UTF8" => Ok(Self::Utf8),
            "ASCII" | "USASCII" | "ANSIX3.41968" | "ISO646US" => Ok(Self::Ascii),
            "ISO88591" | "LATIN1" | "L1" | "CP819" => Ok(Self::Iso8859_1),
            "ISO885915" | "LATIN9" | "L9" => Ok(Self::Iso8859_15),
            "WINDOWS1252" | "CP1252" | "MSANSI" => Ok(Self::Windows1252),
            "UTF16" => Ok(Self::Utf16),
            "UTF16LE" | "UCS2LE" => Ok(Self::Utf16Le),
            "UTF16BE" | "UCS2BE" => Ok(Self::Utf16Be),
            "UTF32" => Ok(Self::Utf32),
            "UTF32LE" | "UCS4LE" => Ok(Self::Utf32Le),
            "UTF32BE" | "UCS4BE" => Ok(Self::Utf32Be),
            _ => Err(VlcError::Unsupported(format!("unsupported charset: {name}"))),
        }
    }
}

/// Formats a UTF-8 string from [`fmt::Arguments`] and writes it to `stream`.
///
/// Mirrors `utf8_vfprintf` in `src/text/unicode.c`, returning the number of
/// UTF-8 bytes written on success.
pub fn utf8_vfprintf<W: Write>(stream: &mut W, args: fmt::Arguments<'_>) -> VlcResult<usize> {
    let formatted = fmt::format(args);
    stream
        .write_all(formatted.as_bytes())
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(formatted.len())
}

/// Formats a UTF-8 string and writes it to `stream`.
///
/// Mirrors `utf8_fprintf` in `src/text/unicode.c` by delegating to
/// [`utf8_vfprintf`].
pub fn utf8_fprintf<W: Write>(stream: &mut W, args: fmt::Arguments<'_>) -> VlcResult<usize> {
    utf8_vfprintf(stream, args)
}

/// Decodes a single UTF-8 code point from `bytes`, mirroring `vlc_towc`.
///
/// Returns:
/// - `0` when `bytes[0] == 0` (with `*pwc = 0`),
/// - `1..=4` on a valid UTF-8 code point (written to `*pwc`),
/// - `-1` on empty input or any invalid/overlong/surrogate/out-of-range UTF-8 sequence.
pub fn vlc_towc(bytes: &[u8], pwc: &mut u32) -> isize {
    let Some(&c0) = bytes.first() else {
        return -1;
    };

    if (c0 & 0x80) == 0 {
        *pwc = u32::from(c0);
        return if c0 != 0 { 1 } else { 0 };
    }

    if (c0 & 0x40) == 0 {
        return -1; // continuation byte -> error
    }

    let Some(&c1) = bytes.get(1) else {
        return -1;
    };
    if (c1 >> 6) != 2 {
        return -1; // missing continuation byte
    }
    let mut cp = u32::from(c1 & 0x3F);

    if (c0 & 0x20) == 0 {
        cp |= u32::from(c0 & 0x1F) << 6;
        *pwc = cp;
        if cp < 0x80 {
            return -1; // ASCII overlong
        }
        return 2;
    }

    let Some(&c2) = bytes.get(2) else {
        return -1;
    };
    if (c2 >> 6) != 2 {
        return -1; // missing second continuation byte
    }
    cp = (cp << 6) | u32::from(c2 & 0x3F);

    if (c0 & 0x10) == 0 {
        cp |= u32::from(c0 & 0x0F) << 12;
        *pwc = cp;
        if cp < 0x800 {
            return -1; // overlong
        }
        if (0xD800..0xE000).contains(&cp) {
            return -1; // surrogate
        }
        return 3;
    }

    if (c0 & 0x08) == 0 {
        let Some(&c3) = bytes.get(3) else {
            return -1;
        };
        if (c3 >> 6) != 2 {
            return -1; // missing third continuation byte
        }
        cp = (cp << 6) | u32::from(c3 & 0x3F);
        cp |= u32::from(c0 & 0x0F) << 18;
        *pwc = cp;

        if cp < 0x10000 {
            return -1; // overlong (or surrogate)
        }
        if cp >= 0x110000 {
            return -1; // out of Unicode range
        }
        return 4;
    }

    -1
}

/// Idiomatic Rust wrapper around [`vlc_towc`], returning `(Some(char), byte_len)`,
/// `(None, 0)` on a NUL byte, or `VlcError::InvalidArg` on invalid UTF-8.
pub fn vlc_decode_utf8_char(bytes: &[u8]) -> VlcResult<(Option<char>, usize)> {
    let mut cp = 0u32;
    let n = vlc_towc(bytes, &mut cp);
    if n < 0 {
        return Err(VlcError::InvalidArg("invalid UTF-8 sequence".into()));
    }
    if n == 0 {
        return Ok((None, 0));
    }
    let ch = char::from_u32(cp)
        .ok_or_else(|| VlcError::InvalidArg("invalid Unicode scalar value".into()))?;
    Ok((Some(ch), n as usize))
}

/// Byte-slice helper for [`vlc_strcasestr`] that stops at NUL or slice end and
/// rejects invalid UTF-8 sequences, matching `vlc_strcasestr` in `unicode.c`.
pub fn vlc_strcasestr_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let mut hay_off = 0usize;

    loop {
        let mut h_off = hay_off;
        let mut n_off = 0usize;

        loop {
            let mut cpn = 0u32;
            let sn = if n_off >= needle.len() {
                0
            } else {
                vlc_towc(&needle[n_off..], &mut cpn)
            };
            if sn == 0 {
                return Some(hay_off);
            }
            if sn < 0 {
                return None;
            }
            n_off += sn as usize;

            let mut cph = 0u32;
            let sh = if h_off >= haystack.len() {
                0
            } else {
                vlc_towc(&haystack[h_off..], &mut cph)
            };
            if sh <= 0 {
                break;
            }

            let ch_h = char::from_u32(cph)?;
            let ch_n = char::from_u32(cpn)?;
            if !ch_h.to_lowercase().eq(ch_n.to_lowercase()) {
                break;
            }
            h_off += sh as usize;
        }

        let mut dummy = 0u32;
        let step = if hay_off >= haystack.len() {
            0
        } else {
            vlc_towc(&haystack[hay_off..], &mut dummy)
        };
        if step < 0 {
            return None;
        }
        if step == 0 {
            break;
        }
        hay_off += step as usize;
    }

    None
}

/// Searches for `needle` within `haystack` in a Unicode case-insensitive fashion.
///
/// Mirrors `vlc_strcasestr` in `src/text/unicode.c`: returns a slice starting
/// at the first occurrence of `needle` inside `haystack`, or `None` if not found.
pub fn vlc_strcasestr<'a>(haystack: &'a str, needle: &str) -> Option<&'a str> {
    vlc_strcasestr_bytes(haystack.as_bytes(), needle.as_bytes()).map(|idx| &haystack[idx..])
}

const WIN1252_80_9F: [Option<char>; 32] = [
    Some('\u{20AC}'), // 0x80 €
    None,             // 0x81
    Some('\u{201A}'), // 0x82 ‚
    Some('\u{0192}'), // 0x83 ƒ
    Some('\u{201E}'), // 0x84 „
    Some('\u{2026}'), // 0x85 …
    Some('\u{2020}'), // 0x86 †
    Some('\u{2021}'), // 0x87 ‡
    Some('\u{02C6}'), // 0x88 ˆ
    Some('\u{2030}'), // 0x89 ‰
    Some('\u{0160}'), // 0x8A Š
    Some('\u{2039}'), // 0x8B ‹
    Some('\u{0152}'), // 0x8C Œ
    None,             // 0x8D
    Some('\u{017D}'), // 0x8E Ž
    None,             // 0x8F
    None,             // 0x90
    Some('\u{2018}'), // 0x91 ‘
    Some('\u{2019}'), // 0x92 ’
    Some('\u{201C}'), // 0x93 “
    Some('\u{201D}'), // 0x94 ”
    Some('\u{2022}'), // 0x95 •
    Some('\u{2013}'), // 0x96 –
    Some('\u{2014}'), // 0x97 —
    Some('\u{02DC}'), // 0x98 ˜
    Some('\u{2122}'), // 0x99 ™
    Some('\u{0161}'), // 0x9A š
    Some('\u{203A}'), // 0x9B ›
    Some('\u{0153}'), // 0x9C œ
    None,             // 0x9D
    Some('\u{017E}'), // 0x9E ž
    Some('\u{0178}'), // 0x9F Ÿ
];

fn decode_iso8859_15_byte(b: u8) -> char {
    match b {
        0xA4 => '\u{20AC}',
        0xA6 => '\u{0160}',
        0xA8 => '\u{0161}',
        0xB4 => '\u{017D}',
        0xB8 => '\u{017E}',
        0xBC => '\u{0152}',
        0xBD => '\u{0153}',
        0xBE => '\u{0178}',
        _ => char::from(b),
    }
}

fn encode_iso8859_15_char(ch: char) -> Option<u8> {
    match ch {
        '\u{20AC}' => Some(0xA4),
        '\u{0160}' => Some(0xA6),
        '\u{0161}' => Some(0xA8),
        '\u{017D}' => Some(0xB4),
        '\u{017E}' => Some(0xB8),
        '\u{0152}' => Some(0xBC),
        '\u{0153}' => Some(0xBD),
        '\u{0178}' => Some(0xBE),
        // Code points replaced by ISO-8859-15 are not directly representable.
        '\u{00A4}' | '\u{00A6}' | '\u{00A8}' | '\u{00B4}' | '\u{00B8}' | '\u{00BC}'
        | '\u{00BD}' | '\u{00BE}' => None,
        _ => u8::try_from(ch as u32).ok(),
    }
}

fn decode_win1252_byte(b: u8) -> VlcResult<char> {
    if (0x80..=0x9F).contains(&b) {
        WIN1252_80_9F[(b - 0x80) as usize]
            .ok_or_else(|| VlcError::InvalidArg(format!("undefined Windows-1252 byte 0x{b:02X}")))
    } else {
        Ok(char::from(b))
    }
}

fn encode_win1252_char(ch: char) -> Option<u8> {
    let cp = ch as u32;
    if cp < 0x80 || (0xA0..=0xFF).contains(&cp) {
        return Some(cp as u8);
    }
    for (idx, mapped) in WIN1252_80_9F.iter().enumerate() {
        if *mapped == Some(ch) {
            return Some(0x80 + idx as u8);
        }
    }
    None
}

fn decode_utf16(data: &[u8], little_endian: bool) -> VlcResult<String> {
    if data.len() % 2 != 0 {
        return Err(VlcError::InvalidArg("odd byte count in UTF-16 input".into()));
    }
    let units = data.chunks_exact(2).map(|c| {
        if little_endian {
            u16::from_le_bytes([c[0], c[1]])
        } else {
            u16::from_be_bytes([c[0], c[1]])
        }
    });
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-16 sequence: {e}")))
}

fn encode_utf16_into(input: &str, out: &mut Vec<u8>, little_endian: bool) {
    let mut buf = [0u16; 2];
    for ch in input.chars() {
        for unit in ch.encode_utf16(&mut buf).iter().copied() {
            let bytes = if little_endian {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            };
            out.extend_from_slice(&bytes);
        }
    }
}

fn decode_utf32(data: &[u8], little_endian: bool) -> VlcResult<String> {
    if data.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(
            "byte count not divisible by 4 in UTF-32 input".into(),
        ));
    }
    let mut out = String::with_capacity(data.len() / 4);
    for c in data.chunks_exact(4) {
        let cp = if little_endian {
            u32::from_le_bytes([c[0], c[1], c[2], c[3]])
        } else {
            u32::from_be_bytes([c[0], c[1], c[2], c[3]])
        };
        let ch = char::from_u32(cp)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid UTF-32 scalar 0x{cp:08X}")))?;
        out.push(ch);
    }
    Ok(out)
}

fn encode_utf32_into(input: &str, out: &mut Vec<u8>, little_endian: bool) {
    for ch in input.chars() {
        let cp = ch as u32;
        let bytes = if little_endian {
            cp.to_le_bytes()
        } else {
            cp.to_be_bytes()
        };
        out.extend_from_slice(&bytes);
    }
}

/// Converts a byte buffer from `charset` into a UTF-8 `String`.
///
/// Mirrors `FromCharset` in `src/text/unicode.c`.
pub fn from_charset(charset: &str, data: &[u8]) -> VlcResult<String> {
    match Charset::parse(charset)? {
        Charset::Utf8 => std::str::from_utf8(data)
            .map(str::to_owned)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 input: {e}"))),
        Charset::Ascii => {
            if let Some(pos) = data.iter().position(|&b| b >= 0x80) {
                return Err(VlcError::InvalidArg(format!(
                    "non-ASCII byte 0x{:02X} at offset {pos}",
                    data[pos]
                )));
            }
            Ok(data.iter().map(|&b| char::from(b)).collect())
        }
        Charset::Iso8859_1 => Ok(data.iter().map(|&b| char::from(b)).collect()),
        Charset::Iso8859_15 => Ok(data.iter().map(|&b| decode_iso8859_15_byte(b)).collect()),
        Charset::Windows1252 => data.iter().map(|&b| decode_win1252_byte(b)).collect(),
        Charset::Utf16Le => decode_utf16(data, true),
        Charset::Utf16Be => decode_utf16(data, false),
        Charset::Utf16 => match data {
            [0xFF, 0xFE, rest @ ..] => decode_utf16(rest, true),
            [0xFE, 0xFF, rest @ ..] => decode_utf16(rest, false),
            _ => decode_utf16(data, false),
        },
        Charset::Utf32Le => decode_utf32(data, true),
        Charset::Utf32Be => decode_utf32(data, false),
        Charset::Utf32 => match data {
            [0xFF, 0xFE, 0x00, 0x00, rest @ ..] => decode_utf32(rest, true),
            [0x00, 0x00, 0xFE, 0xFF, rest @ ..] => decode_utf32(rest, false),
            _ => decode_utf32(data, false),
        },
    }
}

/// Converts a UTF-8 string into the requested target `charset`.
///
/// Mirrors `ToCharset` in `src/text/unicode.c`, returning the encoded byte
/// payload (without a synthetic C NUL terminator).
pub fn to_charset(charset: &str, input: &str) -> VlcResult<Vec<u8>> {
    match Charset::parse(charset)? {
        Charset::Utf8 => Ok(input.as_bytes().to_vec()),
        Charset::Ascii => {
            if !input.is_ascii() {
                return Err(VlcError::InvalidArg(
                    "input contains non-ASCII characters".into(),
                ));
            }
            Ok(input.as_bytes().to_vec())
        }
        Charset::Iso8859_1 => {
            let mut out = Vec::with_capacity(input.len());
            for ch in input.chars() {
                let b = u8::try_from(ch as u32).map_err(|_| {
                    VlcError::InvalidArg(format!("character {ch:?} not representable in ISO-8859-1"))
                })?;
                out.push(b);
            }
            Ok(out)
        }
        Charset::Iso8859_15 => {
            let mut out = Vec::with_capacity(input.len());
            for ch in input.chars() {
                let b = encode_iso8859_15_char(ch).ok_or_else(|| {
                    VlcError::InvalidArg(format!(
                        "character {ch:?} not representable in ISO-8859-15"
                    ))
                })?;
                out.push(b);
            }
            Ok(out)
        }
        Charset::Windows1252 => {
            let mut out = Vec::with_capacity(input.len());
            for ch in input.chars() {
                let b = encode_win1252_char(ch).ok_or_else(|| {
                    VlcError::InvalidArg(format!(
                        "character {ch:?} not representable in Windows-1252"
                    ))
                })?;
                out.push(b);
            }
            Ok(out)
        }
        Charset::Utf16Le => {
            let mut out = Vec::with_capacity(input.len() * 2);
            encode_utf16_into(input, &mut out, true);
            Ok(out)
        }
        Charset::Utf16Be => {
            let mut out = Vec::with_capacity(input.len() * 2);
            encode_utf16_into(input, &mut out, false);
            Ok(out)
        }
        Charset::Utf16 => {
            let mut out = Vec::with_capacity(2 + input.len() * 2);
            out.extend_from_slice(&[0xFE, 0xFF]);
            encode_utf16_into(input, &mut out, false);
            Ok(out)
        }
        Charset::Utf32Le => {
            let mut out = Vec::with_capacity(input.chars().count() * 4);
            encode_utf32_into(input, &mut out, true);
            Ok(out)
        }
        Charset::Utf32Be => {
            let mut out = Vec::with_capacity(input.chars().count() * 4);
            encode_utf32_into(input, &mut out, false);
            Ok(out)
        }
        Charset::Utf32 => {
            let mut out = Vec::with_capacity(4 + input.chars().count() * 4);
            out.extend_from_slice(&[0x00, 0x00, 0xFE, 0xFF]);
            encode_utf32_into(input, &mut out, false);
            Ok(out)
        }
    }
}

/// C-ABI-style wrapper for [`from_charset`], matching `FromCharset` in `src/text/unicode.c`.
#[allow(non_snake_case)]
pub fn FromCharset(charset: &str, data: &[u8]) -> VlcResult<String> {
    from_charset(charset, data)
}

/// C-ABI-style wrapper for [`to_charset`], matching `ToCharset` in `src/text/unicode.c`.
///
/// Appends the encoded NUL terminator to the returned buffer while returning
/// the encoded byte count (excluding the NUL terminator) in `outsize`.
#[allow(non_snake_case)]
pub fn ToCharset(charset: &str, input: &str, outsize: &mut usize) -> VlcResult<Vec<u8>> {
    let parsed = Charset::parse(charset)?;
    let mut payload = to_charset(charset, input)?;
    *outsize = payload.len();
    let nul_len = match parsed {
        Charset::Utf16 | Charset::Utf16Le | Charset::Utf16Be => 2,
        Charset::Utf32 | Charset::Utf32Le | Charset::Utf32Be => 4,
        _ => 1,
    };
    payload.resize(payload.len() + nul_len, 0);
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlc_towc_valid_and_invalid_sequences() {
        let mut cp = 0u32;
        assert_eq!(vlc_towc(b"\0", &mut cp), 0);
        assert_eq!(cp, 0);

        assert_eq!(vlc_towc(b"A", &mut cp), 1);
        assert_eq!(cp, b'A' as u32);

        // 2-byte 'é' (U+00E9)
        assert_eq!(vlc_towc("é".as_bytes(), &mut cp), 2);
        assert_eq!(cp, 0x00E9);

        // 3-byte '€' (U+20AC)
        assert_eq!(vlc_towc("€".as_bytes(), &mut cp), 3);
        assert_eq!(cp, 0x20AC);

        // 4-byte '😀' (U+1F600)
        assert_eq!(vlc_towc("😀".as_bytes(), &mut cp), 4);
        assert_eq!(cp, 0x1F600);

        // Invalid: continuation byte, overlong, surrogate, out-of-range, truncated
        assert_eq!(vlc_towc(b"\x80", &mut cp), -1);
        assert_eq!(vlc_towc(b"\xC0\x80", &mut cp), -1);
        assert_eq!(vlc_towc(b"\xED\xA0\x80", &mut cp), -1);
        assert_eq!(vlc_towc(b"\xF4\x90\x80\x80", &mut cp), -1);
        assert_eq!(vlc_towc(b"\xE2\x82", &mut cp), -1);
    }

    #[test]
    fn vlc_strcasestr_unicode_matching() {
        let hay = "Hello ÄÖÜ World";
        assert_eq!(vlc_strcasestr(hay, ""), Some(hay));
        assert_eq!(vlc_strcasestr(hay, "äöü"), Some("ÄÖÜ World"));
        assert_eq!(vlc_strcasestr(hay, "world"), Some("World"));
        assert_eq!(vlc_strcasestr(hay, "missing"), None);
        assert_eq!(vlc_strcasestr_bytes(b"\xFFabc", b"a"), None);
    }

    #[test]
    fn charset_roundtrips_and_nul_size() {
        let text = "Café € 100%";
        let cp1252 = to_charset("Windows-1252", text).expect("cp1252 encode");
        assert_eq!(from_charset("CP1252", &cp1252).expect("cp1252 decode"), text);

        let iso15 = to_charset("ISO-8859-15", text).expect("iso15 encode");
        assert_eq!(
            from_charset("latin9", &iso15).expect("iso15 decode"),
            text
        );

        let mut outsize = 0usize;
        let utf16_c = ToCharset("UTF-16LE", "Hi😀", &mut outsize).expect("utf16le");
        assert_eq!(outsize, 8);
        assert_eq!(utf16_c.len(), 10);
        assert_eq!(
            from_charset("UTF-16LE", &utf16_c[..outsize]).expect("utf16le decode"),
            "Hi😀"
        );
    }

    #[test]
    fn utf8_fprintf_writes_formatted_bytes() {
        let mut buf = Vec::new();
        let written = utf8_fprintf(&mut buf, format_args!("vlc: {} ({})", "unicode", 42))
            .expect("write formatted utf8");
        assert_eq!(written, buf.len());
        assert_eq!(buf, b"vlc: unicode (42)");
    }
}
