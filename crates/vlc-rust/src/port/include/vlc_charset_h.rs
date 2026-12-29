//! Pure-Rust port of `videolan/vlc` [`include/vlc_charset.h`](https://code.videolan.org/videolan/vlc/-/blob/master/include/vlc_charset.h).
//!
//! Copyright (C) 2003-2005 VLC authors and VideoLAN
//! Copyright (C) 2005-2010 Rémi Denis-Courmont
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).
//!
//! Provides UTF-8 decoding and validation (`vlc_towc`, `is_utf8`, `is_ascii`,
//! `ensure_utf8`), character-set conversion (`VlcIconv`, `vlc_iconv_open`,
//! `vlc_iconv`, `vlc_iconv_close`, `from_charset`, `to_charset`, `from_latin1`),
//! wide/code-page helpers (`from_wide`, `to_wide`, `from_code_page`,
//! `to_code_page`, `from_ansi`, `to_ansi`, `from_locale`, `to_locale`),
//! case-insensitive UTF-8 substring search (`vlc_strcasestr`), and C-locale
//! numeric parsing and formatting (`vlc_strtod_c`, `vlc_strtof_c`, `vlc_atof_c`,
//! `vlc_asprintf_c`, `vlc_fprintf_c`, `vlc_sscanf_c`).

use std::fmt;
use std::io::Write;

use crate::prelude::*;

/// Sentinel error return value matching C `VLC_ICONV_ERR ((size_t)-1)`.
pub const VLC_ICONV_ERR: usize = usize::MAX;

/// Decodes a single Unicode code point from a UTF-8 byte slice (`vlc_towc`).
///
/// Mirrors the C `vlc_towc` return contract:
/// - `0`: `bytes` is empty or starts with a NUL byte (`0x00`), setting `*pwc = 0`.
/// - `1..=4`: number of bytes occupied by the decoded valid code point stored in `*pwc`.
/// - `-1`: invalid, truncated, overlong, or surrogate UTF-8 sequence.
pub fn vlc_towc(bytes: &[u8], pwc: &mut u32) -> isize {
    if bytes.is_empty() {
        *pwc = 0;
        return 0;
    }

    let c0 = bytes[0];
    if (c0 & 0x80) == 0 {
        *pwc = c0 as u32;
        return if c0 != 0 { 1 } else { 0 };
    }

    if (c0 & 0x40) == 0 {
        return -1;
    }

    if bytes.len() < 2 {
        return -1;
    }
    let c1 = bytes[1];
    if (c1 >> 6) != 2 {
        return -1;
    }
    let mut cp = (c1 & 0x3F) as u32;

    if (c0 & 0x20) == 0 {
        cp |= ((c0 & 0x1F) as u32) << 6;
        if cp < 0x80 {
            return -1;
        }
        *pwc = cp;
        return 2;
    }

    if bytes.len() < 3 {
        return -1;
    }
    let c2 = bytes[2];
    if (c2 >> 6) != 2 {
        return -1;
    }
    cp = (cp << 6) | ((c2 & 0x3F) as u32);

    if (c0 & 0x10) == 0 {
        cp |= ((c0 & 0x0F) as u32) << 12;
        if cp < 0x800 || (0xD800..0xE000).contains(&cp) {
            return -1;
        }
        *pwc = cp;
        return 3;
    }

    if (c0 & 0x08) == 0 {
        if bytes.len() < 4 {
            return -1;
        }
        let c3 = bytes[3];
        if (c3 >> 6) != 2 {
            return -1;
        }
        cp = (cp << 6) | ((c3 & 0x3F) as u32) | (((c0 & 0x0F) as u32) << 18);
        if !(0x10000..0x110000).contains(&cp) {
            return -1;
        }
        *pwc = cp;
        return 4;
    }

    -1
}

/// Checks whether `bytes` (up to the first NUL byte or end of slice) is valid UTF-8 (`IsUTF8`).
///
/// Returns `Some(&str)` covering the valid UTF-8 prefix before any NUL byte, or
/// `None` if an invalid UTF-8 sequence is encountered.
pub fn is_utf8(bytes: &[u8]) -> Option<&str> {
    let mut pos = 0;
    let mut cp = 0u32;
    loop {
        let n = vlc_towc(&bytes[pos..], &mut cp);
        if n == 0 {
            return std::str::from_utf8(&bytes[..pos]).ok();
        }
        if n < 0 {
            return None;
        }
        pos += n as usize;
    }
}

/// Checks whether `bytes` (up to the first NUL byte or end of slice) is valid 7-bit ASCII (`IsASCII`).
///
/// Non-printable ASCII bytes `1..=31` are permitted. Returns `Some(&str)` if all
/// bytes before NUL/end are `< 0x80`, or `None` otherwise.
pub fn is_ascii(bytes: &[u8]) -> Option<&str> {
    let mut pos = 0;
    for &b in bytes {
        if b == 0 {
            break;
        }
        if b >= 0x80 {
            return None;
        }
        pos += 1;
    }
    std::str::from_utf8(&bytes[..pos]).ok()
}

/// Replaces invalid or overlong UTF-8 byte sequences in place with `'?'` (`EnsureUTF8`).
///
/// Stops at the first NUL byte (`0x00`) or end of slice.
/// Returns `true` if the input was already valid UTF-8 (no modifications made),
/// or `false` if one or more invalid bytes were replaced.
pub fn ensure_utf8(bytes: &mut [u8]) -> bool {
    let mut pos = 0;
    let mut cp = 0u32;
    let mut clean = true;
    loop {
        let n = vlc_towc(&bytes[pos..], &mut cp);
        if n == 0 {
            return clean;
        }
        if n > 0 {
            pos += n as usize;
        } else {
            bytes[pos] = b'?';
            pos += 1;
            clean = false;
        }
    }
}

/// Supported character encodings for pure-Rust `vlc_iconv` / `FromCharset` / `ToCharset`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcCharset {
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

impl VlcCharset {
    /// Parses a charset/encoding name (case-insensitive, ignoring `-`, `_`, and whitespace).
    ///
    /// An empty string resolves to `Utf8` (matching VLC's locale default in a UTF-8 environment).
    pub fn from_name(name: &str) -> VlcResult<Self> {
        let normalized: String = name
            .trim()
            .bytes()
            .filter(|b| !matches!(b, b'-' | b'_' | b' '))
            .map(|b| b.to_ascii_uppercase() as char)
            .collect();

        match normalized.as_str() {
            "" | "UTF8" | "CP65001" => Ok(Self::Utf8),
            "ASCII" | "USASCII" | "ANSIX3.41968" | "ISO646US" | "CP20127" => Ok(Self::Ascii),
            "ISO88591" | "LATIN1" | "L1" | "IBM819" | "CP819" | "CP28591" => Ok(Self::Iso8859_1),
            "ISO885915" | "LATIN9" | "LATIN0" | "L9" | "CP28605" => Ok(Self::Iso8859_15),
            "WINDOWS1252" | "CP1252" | "MSANSI" => Ok(Self::Windows1252),
            "UTF16" => Ok(Self::Utf16),
            "UTF16LE" | "UCS2LE" | "CP1200" => Ok(Self::Utf16Le),
            "UTF16BE" | "UCS2BE" | "UCS2" | "CP1201" => Ok(Self::Utf16Be),
            "UTF32" => Ok(Self::Utf32),
            "UTF32LE" | "UCS4LE" | "CP12000" => Ok(Self::Utf32Le),
            "UTF32BE" | "UCS4BE" | "UCS4" | "CP12001" => Ok(Self::Utf32Be),
            _ => Err(VlcError::Unsupported(format!("unsupported charset: {name}"))),
        }
    }
}

/// Error conditions returned by [`vlc_iconv`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcIconvError {
    /// Invalid or unrepresentable byte/codepoint sequence (`EILSEQ`).
    IllegalSequence,
    /// Input ends mid-character (`EINVAL`).
    IncompleteSequence,
    /// Output buffer has insufficient remaining space (`E2BIG`).
    OutputTooSmall,
}

impl fmt::Display for VlcIconvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IllegalSequence => write!(f, "illegal byte sequence"),
            Self::IncompleteSequence => write!(f, "incomplete multibyte sequence"),
            Self::OutputTooSmall => write!(f, "output buffer too small"),
        }
    }
}

impl std::error::Error for VlcIconvError {}

impl From<VlcIconvError> for VlcError {
    fn from(err: VlcIconvError) -> Self {
        match err {
            VlcIconvError::IllegalSequence => Self::InvalidArg(err.to_string()),
            VlcIconvError::IncompleteSequence => Self::InvalidArg(err.to_string()),
            VlcIconvError::OutputTooSmall => Self::NoMem,
        }
    }
}

/// Stateful pure-Rust character set conversion handle (`vlc_iconv_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcIconv {
    from: VlcCharset,
    to: VlcCharset,
    bom_written: bool,
    resolved_from_le: Option<bool>,
}

/// Opens a character set conversion descriptor from `fromcode` to `tocode` (`vlc_iconv_open`).
pub fn vlc_iconv_open(tocode: &str, fromcode: &str) -> VlcResult<VlcIconv> {
    let to = VlcCharset::from_name(tocode)?;
    let from = VlcCharset::from_name(fromcode)?;
    Ok(VlcIconv {
        from,
        to,
        bom_written: false,
        resolved_from_le: None,
    })
}

/// Closes a character set conversion handle (`vlc_iconv_close`), returning `0`.
pub fn vlc_iconv_close(_cd: VlcIconv) -> i32 {
    0
}

const CP1252_80_9F: [Option<char>; 32] = [
    Some('\u{20AC}'), // 0x80
    None,             // 0x81
    Some('\u{201A}'), // 0x82
    Some('\u{0192}'), // 0x83
    Some('\u{201E}'), // 0x84
    Some('\u{2026}'), // 0x85
    Some('\u{2020}'), // 0x86
    Some('\u{2021}'), // 0x87
    Some('\u{02C6}'), // 0x88
    Some('\u{2030}'), // 0x89
    Some('\u{0160}'), // 0x8A
    Some('\u{2039}'), // 0x8B
    Some('\u{0152}'), // 0x8C
    None,             // 0x8D
    Some('\u{017D}'), // 0x8E
    None,             // 0x8F
    None,             // 0x90
    Some('\u{2018}'), // 0x91
    Some('\u{2019}'), // 0x92
    Some('\u{201C}'), // 0x93
    Some('\u{201D}'), // 0x94
    Some('\u{2022}'), // 0x95
    Some('\u{2013}'), // 0x96
    Some('\u{2014}'), // 0x97
    Some('\u{02DC}'), // 0x98
    Some('\u{2122}'), // 0x99
    Some('\u{0161}'), // 0x9A
    Some('\u{203A}'), // 0x9B
    Some('\u{0153}'), // 0x9C
    None,             // 0x9D
    Some('\u{017E}'), // 0x9E
    Some('\u{0178}'), // 0x9F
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
        _ => b as char,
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
        '\u{00A4}' | '\u{00A6}' | '\u{00A8}' | '\u{00B4}' | '\u{00B8}' | '\u{00BC}'
        | '\u{00BD}' | '\u{00BE}' => None,
        c if (c as u32) <= 0xFF => Some(c as u8),
        _ => None,
    }
}

fn encode_cp1252_char(ch: char) -> Option<u8> {
    let u = ch as u32;
    if u < 0x80 || (0xA0..=0xFF).contains(&u) {
        return Some(u as u8);
    }
    for (idx, entry) in CP1252_80_9F.iter().enumerate() {
        if *entry == Some(ch) {
            return Some(0x80 + idx as u8);
        }
    }
    None
}

fn read_u16(b0: u8, b1: u8, little_endian: bool) -> u16 {
    if little_endian {
        u16::from_le_bytes([b0, b1])
    } else {
        u16::from_be_bytes([b0, b1])
    }
}

fn read_u32(b: &[u8], little_endian: bool) -> u32 {
    let arr = [b[0], b[1], b[2], b[3]];
    if little_endian {
        u32::from_le_bytes(arr)
    } else {
        u32::from_be_bytes(arr)
    }
}

fn decode_one_char(cd: &mut VlcIconv, input: &[u8]) -> Result<(char, usize), VlcIconvError> {
    if input.is_empty() {
        return Err(VlcIconvError::IncompleteSequence);
    }

    match cd.from {
        VlcCharset::Utf8 => {
            let b0 = input[0];
            if b0 < 0x80 {
                return Ok((b0 as char, 1));
            }
            let expected_len = if (b0 & 0xE0) == 0xC0 {
                2
            } else if (b0 & 0xF0) == 0xE0 {
                3
            } else if (b0 & 0xF8) == 0xF0 {
                4
            } else {
                return Err(VlcIconvError::IllegalSequence);
            };

            if input.len() < expected_len {
                for &b in &input[1..] {
                    if (b >> 6) != 2 {
                        return Err(VlcIconvError::IllegalSequence);
                    }
                }
                return Err(VlcIconvError::IncompleteSequence);
            }

            let mut cp = 0u32;
            let n = vlc_towc(&input[..expected_len], &mut cp);
            if n <= 0 {
                return Err(VlcIconvError::IllegalSequence);
            }
            let ch = char::from_u32(cp).ok_or(VlcIconvError::IllegalSequence)?;
            Ok((ch, n as usize))
        }
        VlcCharset::Ascii => {
            let b = input[0];
            if b >= 0x80 {
                Err(VlcIconvError::IllegalSequence)
            } else {
                Ok((b as char, 1))
            }
        }
        VlcCharset::Iso8859_1 => Ok((input[0] as char, 1)),
        VlcCharset::Iso8859_15 => Ok((decode_iso8859_15_byte(input[0]), 1)),
        VlcCharset::Windows1252 => {
            let b = input[0];
            if (0x80..=0x9F).contains(&b) {
                let ch = CP1252_80_9F[(b - 0x80) as usize].ok_or(VlcIconvError::IllegalSequence)?;
                Ok((ch, 1))
            } else {
                Ok((b as char, 1))
            }
        }
        VlcCharset::Utf16 | VlcCharset::Utf16Le | VlcCharset::Utf16Be => {
            let mut offset = 0;
            let le = match cd.from {
                VlcCharset::Utf16Le => true,
                VlcCharset::Utf16Be => false,
                VlcCharset::Utf16 => {
                    if let Some(le) = cd.resolved_from_le {
                        le
                    } else {
                        if input.len() < 2 {
                            return Err(VlcIconvError::IncompleteSequence);
                        }
                        if input[0] == 0xFF && input[1] == 0xFE {
                            offset = 2;
                            cd.resolved_from_le = Some(true);
                            true
                        } else if input[0] == 0xFE && input[1] == 0xFF {
                            offset = 2;
                            cd.resolved_from_le = Some(false);
                            false
                        } else {
                            cd.resolved_from_le = Some(false);
                            false
                        }
                    }
                }
                _ => false,
            };

            if input.len() - offset < 2 {
                return Err(VlcIconvError::IncompleteSequence);
            }
            let u1 = read_u16(input[offset], input[offset + 1], le);
            if (0xDC00..=0xDFFF).contains(&u1) {
                return Err(VlcIconvError::IllegalSequence);
            }
            if (0xD800..=0xDBFF).contains(&u1) {
                if input.len() - offset < 4 {
                    return Err(VlcIconvError::IncompleteSequence);
                }
                let u2 = read_u16(input[offset + 2], input[offset + 3], le);
                if !(0xDC00..=0xDFFF).contains(&u2) {
                    return Err(VlcIconvError::IllegalSequence);
                }
                let cp = 0x10000 + ((((u1 as u32) - 0xD800) << 10) | ((u2 as u32) - 0xDC00));
                let ch = char::from_u32(cp).ok_or(VlcIconvError::IllegalSequence)?;
                Ok((ch, offset + 4))
            } else {
                let ch = char::from_u32(u1 as u32).ok_or(VlcIconvError::IllegalSequence)?;
                Ok((ch, offset + 2))
            }
        }
        VlcCharset::Utf32 | VlcCharset::Utf32Le | VlcCharset::Utf32Be => {
            let mut offset = 0;
            let le = match cd.from {
                VlcCharset::Utf32Le => true,
                VlcCharset::Utf32Be => false,
                VlcCharset::Utf32 => {
                    if let Some(le) = cd.resolved_from_le {
                        le
                    } else {
                        if input.len() < 4 {
                            return Err(VlcIconvError::IncompleteSequence);
                        }
                        if input[0..4] == [0xFF, 0xFE, 0x00, 0x00] {
                            offset = 4;
                            cd.resolved_from_le = Some(true);
                            true
                        } else if input[0..4] == [0x00, 0x00, 0xFE, 0xFF] {
                            offset = 4;
                            cd.resolved_from_le = Some(false);
                            false
                        } else {
                            cd.resolved_from_le = Some(false);
                            false
                        }
                    }
                }
                _ => false,
            };

            if input.len() - offset < 4 {
                return Err(VlcIconvError::IncompleteSequence);
            }
            let cp = read_u32(&input[offset..offset + 4], le);
            let ch = char::from_u32(cp).ok_or(VlcIconvError::IllegalSequence)?;
            Ok((ch, offset + 4))
        }
    }
}

fn encode_one_char(
    cd: &mut VlcIconv,
    ch: char,
    outbuf: &mut [u8],
) -> Result<usize, VlcIconvError> {
    match cd.to {
        VlcCharset::Utf8 => {
            let len = ch.len_utf8();
            if outbuf.len() < len {
                return Err(VlcIconvError::OutputTooSmall);
            }
            ch.encode_utf8(&mut outbuf[..len]);
            Ok(len)
        }
        VlcCharset::Ascii => {
            if !ch.is_ascii() {
                return Err(VlcIconvError::IllegalSequence);
            }
            if outbuf.is_empty() {
                return Err(VlcIconvError::OutputTooSmall);
            }
            outbuf[0] = ch as u8;
            Ok(1)
        }
        VlcCharset::Iso8859_1 => {
            let u = ch as u32;
            if u > 0xFF {
                return Err(VlcIconvError::IllegalSequence);
            }
            if outbuf.is_empty() {
                return Err(VlcIconvError::OutputTooSmall);
            }
            outbuf[0] = u as u8;
            Ok(1)
        }
        VlcCharset::Iso8859_15 => {
            let b = encode_iso8859_15_char(ch).ok_or(VlcIconvError::IllegalSequence)?;
            if outbuf.is_empty() {
                return Err(VlcIconvError::OutputTooSmall);
            }
            outbuf[0] = b;
            Ok(1)
        }
        VlcCharset::Windows1252 => {
            let b = encode_cp1252_char(ch).ok_or(VlcIconvError::IllegalSequence)?;
            if outbuf.is_empty() {
                return Err(VlcIconvError::OutputTooSmall);
            }
            outbuf[0] = b;
            Ok(1)
        }
        VlcCharset::Utf16 | VlcCharset::Utf16Le | VlcCharset::Utf16Be => {
            let le = cd.to == VlcCharset::Utf16Le;
            let mut tmp = [0u16; 2];
            let units = ch.encode_utf16(&mut tmp);
            let bom_bytes = if cd.to == VlcCharset::Utf16 && !cd.bom_written {
                2
            } else {
                0
            };
            let needed = bom_bytes + units.len() * 2;
            if outbuf.len() < needed {
                return Err(VlcIconvError::OutputTooSmall);
            }
            let mut pos = 0;
            if bom_bytes == 2 {
                outbuf[0..2].copy_from_slice(&[0xFE, 0xFF]);
                pos += 2;
                cd.bom_written = true;
            }
            for &u in units.iter() {
                let bytes = if le { u.to_le_bytes() } else { u.to_be_bytes() };
                outbuf[pos..pos + 2].copy_from_slice(&bytes);
                pos += 2;
            }
            Ok(pos)
        }
        VlcCharset::Utf32 | VlcCharset::Utf32Le | VlcCharset::Utf32Be => {
            let le = cd.to == VlcCharset::Utf32Le;
            let bom_bytes = if cd.to == VlcCharset::Utf32 && !cd.bom_written {
                4
            } else {
                0
            };
            let needed = bom_bytes + 4;
            if outbuf.len() < needed {
                return Err(VlcIconvError::OutputTooSmall);
            }
            let mut pos = 0;
            if bom_bytes == 4 {
                outbuf[0..4].copy_from_slice(&[0x00, 0x00, 0xFE, 0xFF]);
                pos += 4;
                cd.bom_written = true;
            }
            let u = ch as u32;
            let bytes = if le { u.to_le_bytes() } else { u.to_be_bytes() };
            outbuf[pos..pos + 4].copy_from_slice(&bytes);
            pos += 4;
            Ok(pos)
        }
    }
}

/// Converts bytes from `inbuf` into `outbuf` using `cd` (`vlc_iconv`).
///
/// Returns `(bytes_consumed, bytes_written)` when all input is converted, or a
/// [`VlcIconvError`] on illegal/incomplete input or insufficient output space.
pub fn vlc_iconv(
    cd: &mut VlcIconv,
    inbuf: &[u8],
    outbuf: &mut [u8],
) -> Result<(usize, usize), VlcIconvError> {
    let mut in_pos = 0usize;
    let mut out_pos = 0usize;

    while in_pos < inbuf.len() {
        let saved_bom_written = cd.bom_written;
        let saved_le = cd.resolved_from_le;

        let (ch, consumed) = decode_one_char(cd, &inbuf[in_pos..])?;
        match encode_one_char(cd, ch, &mut outbuf[out_pos..]) {
            Ok(written) => {
                in_pos += consumed;
                out_pos += written;
            }
            Err(err) => {
                cd.bom_written = saved_bom_written;
                cd.resolved_from_le = saved_le;
                return Err(err);
            }
        }
    }

    Ok((in_pos, out_pos))
}

/// Converts a byte slice from `charset` to a UTF-8 `String` (`FromCharset`).
pub fn from_charset(charset: &str, data: &[u8]) -> VlcResult<String> {
    let mut cd = vlc_iconv_open("UTF-8", charset)?;
    let mut out = Vec::with_capacity(data.len().saturating_mul(2).max(16));
    let mut in_pos = 0usize;

    while in_pos < data.len() {
        let (ch, consumed) = decode_one_char(&mut cd, &data[in_pos..]).map_err(VlcError::from)?;
        let mut buf = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buf);
        out.extend_from_slice(encoded.as_bytes());
        in_pos += consumed;
    }

    String::from_utf8(out).map_err(|e| VlcError::InvalidArg(e.to_string()))
}

/// Converts a UTF-8 string to the given `charset` (`ToCharset`).
///
/// Mirrors VLC's `ToCharset` semantics: encodes the string payload without
/// appending a NUL terminator byte to the returned buffer.
pub fn to_charset(charset: &str, input: &str) -> VlcResult<Vec<u8>> {
    let mut cd = vlc_iconv_open(charset, "UTF-8")?;
    let mut out = Vec::with_capacity(input.len().saturating_mul(4).max(16));
    let mut scratch = [0u8; 8];

    for ch in input.chars() {
        let written = encode_one_char(&mut cd, ch, &mut scratch).map_err(VlcError::from)?;
        out.extend_from_slice(&scratch[..written]);
    }

    Ok(out)
}

/// Writes UTF-8 formatted arguments to `writer` (`utf8_vfprintf` / `utf8_fprintf`).
pub fn utf8_fprintf<W: Write>(writer: &mut W, args: fmt::Arguments<'_>) -> std::io::Result<usize> {
    let formatted = fmt::format(args);
    writer.write_all(formatted.as_bytes())?;
    Ok(formatted.len())
}

/// Case-insensitive UTF-8 substring search (`vlc_strcasestr`).
///
/// Searches `haystack` for the first occurrence of `needle`, comparing decoded
/// Unicode code points via `char::to_lowercase()` regardless of system locale.
/// Returns `Some` slice starting at the match, or `None` if not found.
pub fn vlc_strcasestr<'a>(haystack: &'a str, needle: &str) -> Option<&'a str> {
    if needle.is_empty() {
        return Some(haystack);
    }

    for (start_idx, _) in haystack.char_indices() {
        let mut h_chars = haystack[start_idx..].chars();
        let mut n_chars = needle.chars();
        let mut matched = true;

        for n_ch in &mut n_chars {
            match h_chars.next() {
                Some(h_ch) if h_ch.to_lowercase().eq(n_ch.to_lowercase()) => {}
                _ => {
                    matched = false;
                    break;
                }
            }
        }

        if matched {
            return Some(&haystack[start_idx..]);
        }
    }

    None
}

/// Byte-slice variant of [`vlc_strcasestr`] validating UTF-8 via [`vlc_towc`].
///
/// Mirrors the C `vlc_strcasestr` behavior on raw C-style byte strings (stopping at NUL
/// and returning `None` if an invalid UTF-8 byte sequence is encountered).
pub fn vlc_strcasestr_bytes<'a>(haystack: &'a [u8], needle: &[u8]) -> Option<&'a [u8]> {
    let mut h_pos = 0usize;
    loop {
        let mut h_cur = h_pos;
        let mut n_cur = 0usize;

        loop {
            let mut cpn = 0u32;
            let sn = vlc_towc(&needle[n_cur..], &mut cpn);
            if sn == 0 {
                return Some(&haystack[h_pos..]);
            }
            if sn < 0 {
                return None;
            }
            n_cur += sn as usize;

            let mut cph = 0u32;
            let sh = vlc_towc(&haystack[h_cur..], &mut cph);
            if sh <= 0 {
                break;
            }
            let ch_h = char::from_u32(cph)?;
            let ch_n = char::from_u32(cpn)?;
            if !ch_h.to_lowercase().eq(ch_n.to_lowercase()) {
                break;
            }
            h_cur += sh as usize;
        }

        let mut dummy = 0u32;
        let step = vlc_towc(&haystack[h_pos..], &mut dummy);
        if step <= 0 {
            return None;
        }
        h_pos += step as usize;
    }
}

/// Decodes a UTF-16 slice (stopping at the first NUL unit if present) into UTF-8 (`FromWide`).
pub fn from_wide(wide: &[u16]) -> VlcResult<String> {
    let end = wide.iter().position(|&u| u == 0).unwrap_or(wide.len());
    char::decode_utf16(wide[..end].iter().copied())
        .collect::<Result<String, _>>()
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-16: {e}")))
}

/// Encodes a UTF-8 string into a NUL-terminated UTF-16 vector (`ToWide`).
pub fn to_wide(utf8: &str) -> Vec<u16> {
    utf8.encode_utf16().chain(std::iter::once(0)).collect()
}

fn charset_from_code_page(cp: u32) -> VlcResult<&'static str> {
    match cp {
        65001 => Ok("UTF-8"),
        20127 => Ok("US-ASCII"),
        28591 => Ok("ISO-8859-1"),
        28605 => Ok("ISO-8859-15"),
        1252 => Ok("WINDOWS-1252"),
        1200 => Ok("UTF-16LE"),
        1201 => Ok("UTF-16BE"),
        12000 => Ok("UTF-32LE"),
        12001 => Ok("UTF-32BE"),
        _ => Err(VlcError::Unsupported(format!("unsupported Windows code page: {cp}"))),
    }
}

/// Converts a UTF-8 string into bytes for the specified numeric code page (`ToCodePage`).
pub fn to_code_page(cp: u32, utf8: &str) -> VlcResult<Vec<u8>> {
    let name = charset_from_code_page(cp)?;
    to_charset(name, utf8)
}

/// Converts bytes in the specified numeric code page into a UTF-8 `String` (`FromCodePage`).
pub fn from_code_page(cp: u32, mb: &[u8]) -> VlcResult<String> {
    let name = charset_from_code_page(cp)?;
    from_charset(name, mb)
}

/// Converts Windows ANSI (CP1252) bytes into UTF-8 (`FromANSI`).
pub fn from_ansi(ansi: &[u8]) -> VlcResult<String> {
    from_code_page(1252, ansi)
}

/// Converts a UTF-8 string into Windows ANSI (CP1252) bytes (`ToANSI`).
pub fn to_ansi(utf8: &str) -> VlcResult<Vec<u8>> {
    to_code_page(1252, utf8)
}

/// Converts locale-encoded bytes into UTF-8 (`FromLocale` / `FromLocaleDup`).
///
/// In pure Rust (UTF-8 native locale), validates UTF-8 when possible and falls back
/// to CP1252/Latin-1 decoding only if the caller explicitly needs charset conversion.
pub fn from_locale(locale: &[u8]) -> VlcResult<String> {
    let end = locale.iter().position(|&b| b == 0).unwrap_or(locale.len());
    std::str::from_utf8(&locale[..end])
        .map(str::to_owned)
        .map_err(|e| VlcError::InvalidArg(e.to_string()))
}

/// Converts a UTF-8 string into owned locale-encoded bytes (`ToLocale` / `ToLocaleDup`).
pub fn to_locale(utf8: &str) -> Vec<u8> {
    utf8.as_bytes().to_vec()
}

/// Converts an ISO-8859-1 (Latin-1) byte slice (stopping at NUL if present) to UTF-8 (`FromLatin1`).
pub fn from_latin1(latin: &[u8]) -> String {
    let end = latin.iter().position(|&b| b == 0).unwrap_or(latin.len());
    let mut out = String::with_capacity(end * 2);
    for &b in &latin[..end] {
        out.push(b as char);
    }
    out
}

fn parse_c_float_token(s: &str) -> Option<(usize, CFloatKind<'_>)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }

    let sign_start = i;
    let negative = match bytes[i] {
        b'-' => {
            i += 1;
            true
        }
        b'+' => {
            i += 1;
            false
        }
        _ => false,
    };

    let rest = &bytes[i..];
    if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case(b"inf") {
        let end = if rest.len() >= 8 && rest[..8].eq_ignore_ascii_case(b"infinity") {
            i + 8
        } else {
            i + 3
        };
        return Some((end, CFloatKind::Infinity { negative }));
    }

    if rest.len() >= 3 && rest[..3].eq_ignore_ascii_case(b"nan") {
        let mut end = i + 3;
        if end < bytes.len() && bytes[end] == b'(' {
            let mut j = end + 1;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b')' {
                end = j + 1;
            }
        }
        return Some((end, CFloatKind::Nan { negative }));
    }

    // Check C99 hexadecimal floating-point: 0[xX]...
    if rest.len() >= 2 && rest[0] == b'0' && (rest[1] == b'x' || rest[1] == b'X') {
        let hex_start = i + 2;
        let mut j = hex_start;
        let mut has_digits = false;
        while j < bytes.len() && bytes[j].is_ascii_hexdigit() {
            has_digits = true;
            j += 1;
        }
        if j < bytes.len() && bytes[j] == b'.' {
            let after_dot = j + 1;
            let mut k = after_dot;
            while k < bytes.len() && bytes[k].is_ascii_hexdigit() {
                has_digits = true;
                k += 1;
            }
            if has_digits {
                j = k;
            }
        }
        if has_digits {
            if j < bytes.len() && (bytes[j] == b'p' || bytes[j] == b'P') {
                let mut e = j + 1;
                if e < bytes.len() && (bytes[e] == b'+' || bytes[e] == b'-') {
                    e += 1;
                }
                let exp_digits_start = e;
                while e < bytes.len() && bytes[e].is_ascii_digit() {
                    e += 1;
                }
                if e > exp_digits_start {
                    j = e;
                }
            }
            return Some((
                j,
                CFloatKind::Hex {
                    negative,
                    body: &s[hex_start..j],
                },
            ));
        }
    }

    // Decimal floating-point
    let dec_start = i;
    let mut j = dec_start;
    let mut has_digits = false;
    while j < bytes.len() && bytes[j].is_ascii_digit() {
        has_digits = true;
        j += 1;
    }
    if j < bytes.len() && bytes[j] == b'.' {
        let mut k = j + 1;
        while k < bytes.len() && bytes[k].is_ascii_digit() {
            has_digits = true;
            k += 1;
        }
        if has_digits {
            j = k;
        }
    }

    if !has_digits {
        return None;
    }

    if j < bytes.len() && (bytes[j] == b'e' || bytes[j] == b'E') {
        let mut e = j + 1;
        if e < bytes.len() && (bytes[e] == b'+' || bytes[e] == b'-') {
            e += 1;
        }
        let exp_digits_start = e;
        while e < bytes.len() && bytes[e].is_ascii_digit() {
            e += 1;
        }
        if e > exp_digits_start {
            j = e;
        }
    }

    Some((j, CFloatKind::Decimal(&s[sign_start..j])))
}

enum CFloatKind<'a> {
    Infinity { negative: bool },
    Nan { negative: bool },
    Decimal(&'a str),
    Hex { negative: bool, body: &'a str },
}

fn eval_hex_float_f64(negative: bool, body: &str) -> f64 {
    let (sig_str, exp2_explicit) = match body.find(['p', 'P']) {
        Some(idx) => {
            let exp_val = body[idx + 1..].parse::<i32>().unwrap_or_else(|e| {
                if body[idx + 1..].starts_with('-') {
                    i32::MIN / 4
                } else {
                    let _ = e;
                    i32::MAX / 4
                }
            });
            (&body[..idx], exp_val)
        }
        None => (body, 0),
    };

    let mut mantissa: u64 = 0;
    let mut exp2: i32 = exp2_explicit;
    let mut seen_dot = false;
    let mut sig_digits = 0usize;

    for b in sig_str.bytes() {
        if b == b'.' {
            seen_dot = true;
            continue;
        }
        let digit = match b {
            b'0'..=b'9' => (b - b'0') as u64,
            b'a'..=b'f' => (b - b'a' + 10) as u64,
            b'A'..=b'F' => (b - b'A' + 10) as u64,
            _ => continue,
        };
        if mantissa == 0 && digit == 0 {
            if seen_dot {
                exp2 = exp2.saturating_sub(4);
            }
            continue;
        }
        if sig_digits < 15 {
            mantissa = (mantissa << 4) | digit;
            sig_digits += 1;
            if seen_dot {
                exp2 = exp2.saturating_sub(4);
            }
        } else if !seen_dot {
            exp2 = exp2.saturating_add(4);
        }
    }

    if mantissa == 0 {
        return if negative { -0.0 } else { 0.0 };
    }

    let mut val = mantissa as f64;
    let mut rem = exp2;
    while rem > 512 {
        val *= 2.0_f64.powi(512);
        rem -= 512;
    }
    while rem < -512 {
        val *= 2.0_f64.powi(-512);
        rem += 512;
    }
    val *= 2.0_f64.powi(rem);
    if negative { -val } else { val }
}

/// Parses a double-precision float in the `"C"` locale (`vlc_strtod_c`).
///
/// Always uses `'.'` as the decimal separator regardless of system locale.
/// Returns `(parsed_value, unparsed_tail)`. If no numeric token could be parsed,
/// returns `(0.0, s)`.
pub fn vlc_strtod_c(s: &str) -> (f64, &str) {
    let Some((end, kind)) = parse_c_float_token(s) else {
        return (0.0, s);
    };
    let val = match kind {
        CFloatKind::Infinity { negative } => {
            if negative {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }
        }
        CFloatKind::Nan { negative } => {
            if negative {
                -f64::NAN
            } else {
                f64::NAN
            }
        }
        CFloatKind::Decimal(tok) => tok.parse::<f64>().unwrap_or(0.0),
        CFloatKind::Hex { negative, body } => eval_hex_float_f64(negative, body),
    };
    (val, &s[end..])
}

/// Parses a single-precision float in the `"C"` locale (`vlc_strtof_c`).
///
/// Always uses `'.'` as the decimal separator regardless of system locale.
/// Returns `(parsed_value, unparsed_tail)`. If no numeric token could be parsed,
/// returns `(0.0, s)`.
pub fn vlc_strtof_c(s: &str) -> (f32, &str) {
    let Some((end, kind)) = parse_c_float_token(s) else {
        return (0.0, s);
    };
    let val = match kind {
        CFloatKind::Infinity { negative } => {
            if negative {
                f32::NEG_INFINITY
            } else {
                f32::INFINITY
            }
        }
        CFloatKind::Nan { negative } => {
            if negative {
                -f32::NAN
            } else {
                f32::NAN
            }
        }
        CFloatKind::Decimal(tok) => tok.parse::<f32>().unwrap_or(0.0),
        CFloatKind::Hex { negative, body } => eval_hex_float_f64(negative, body) as f32,
    };
    (val, &s[end..])
}

/// Parses a double-precision float in the `"C"` locale (`vlc_atof_c`).
pub fn vlc_atof_c(s: &str) -> f64 {
    vlc_strtod_c(s).0
}

/// Formats arguments into a `String` using the `"C"` locale (`vlc_vasprintf_c` / `vlc_asprintf_c`).
///
/// Rust's `core::fmt` always formats numerals using the C/invariant decimal point `'.'`.
pub fn vlc_asprintf_c(args: fmt::Arguments<'_>) -> String {
    fmt::format(args)
}

/// Formats arguments and writes them to `writer` using the `"C"` locale (`vlc_vfprintf_c` / `vlc_fprintf_c`).
pub fn vlc_fprintf_c<W: Write>(writer: &mut W, args: fmt::Arguments<'_>) -> std::io::Result<usize> {
    utf8_fprintf(writer, args)
}

/// Parsed field produced by [`vlc_sscanf_c`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlcScanValue {
    Int(i64),
    Uint(u64),
    Float(f64),
    String(String),
}

fn skip_ws(s: &str) -> &str {
    s.trim_start_matches(|c: char| c.is_ascii_whitespace())
}

fn parse_c_int_token(s: &str, base: u32, signed: bool, max_width: Option<usize>) -> Option<(i64, u64, usize)> {
    let bytes = s.as_bytes();
    let limit = max_width.unwrap_or(bytes.len()).min(bytes.len());
    let mut i = 0;
    let mut neg = false;
    if i < limit && (bytes[i] == b'+' || bytes[i] == b'-') {
        neg = bytes[i] == b'-';
        i += 1;
    }

    let radix = if base == 0 {
        if i + 1 < limit && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            i += 2;
            16
        } else if i < limit && bytes[i] == b'0' {
            8
        } else {
            10
        }
    } else {
        if base == 16 && i + 1 < limit && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            // Only consume 0x prefix if a hex digit follows within width.
            if i + 2 < limit && bytes[i + 2].is_ascii_hexdigit() {
                i += 2;
            }
        }
        base
    };

    let digits_start = i;
    while i < limit && (bytes[i] as char).is_digit(radix) {
        i += 1;
    }
    if i == digits_start {
        return None;
    }

    let mag = u64::from_str_radix(&s[digits_start..i], radix).unwrap_or(u64::MAX);
    if signed {
        let signed_val = if neg {
            if mag >= (i64::MIN as i128).unsigned_abs() as u64 {
                i64::MIN
            } else {
                -(mag as i64)
            }
        } else {
            mag.min(i64::MAX as u64) as i64
        };
        Some((signed_val, mag, i))
    } else {
        let unsigned_val = if neg { mag.wrapping_neg() } else { mag };
        Some((unsigned_val as i64, unsigned_val, i))
    }
}

/// Scans `input` according to a `"C"`-locale `scanf` format string (`vlc_vsscanf_c` / `vlc_sscanf_c`).
///
/// Supports whitespace matching, literal character matching, `%%`, assignment
/// suppression (`*`), field widths, length modifiers (`l`, `ll`, `h`), and conversions
/// `%d`, `%i`, `%u`, `%o`, `%x`, `%X`, `%f`, `%F`, `%e`, `%E`, `%g`, `%G`, `%s`, `%c`.
/// Returns the matched values up to the first mismatch or end of format.
pub fn vlc_sscanf_c(input: &str, format: &str) -> Vec<VlcScanValue> {
    let mut results = Vec::new();
    let mut inp = input;
    let fbytes = format.as_bytes();
    let mut fi = 0usize;

    while fi < fbytes.len() {
        if fbytes[fi].is_ascii_whitespace() {
            while fi < fbytes.len() && fbytes[fi].is_ascii_whitespace() {
                fi += 1;
            }
            inp = skip_ws(inp);
            continue;
        }

        if fbytes[fi] != b'%' {
            let ch = match format[fi..].chars().next() {
                Some(c) => c,
                None => break,
            };
            if let Some(rest) = inp.strip_prefix(ch) {
                inp = rest;
                fi += ch.len_utf8();
                continue;
            } else {
                break;
            }
        }

        fi += 1;
        if fi >= fbytes.len() {
            break;
        }
        if fbytes[fi] == b'%' {
            if let Some(rest) = inp.strip_prefix('%') {
                inp = rest;
                fi += 1;
                continue;
            } else {
                break;
            }
        }

        let suppress = if fbytes[fi] == b'*' {
            fi += 1;
            true
        } else {
            false
        };

        let w_start = fi;
        while fi < fbytes.len() && fbytes[fi].is_ascii_digit() {
            fi += 1;
        }
        let width = if fi > w_start {
            format[w_start..fi].parse::<usize>().ok()
        } else {
            None
        };

        while fi < fbytes.len() && matches!(fbytes[fi], b'h' | b'l' | b'L' | b'z' | b'j' | b't') {
            fi += 1;
        }
        if fi >= fbytes.len() {
            break;
        }

        let spec = fbytes[fi];
        fi += 1;

        match spec {
            b'c' => {
                let count = width.unwrap_or(1);
                let mut end = 0usize;
                let mut taken = 0usize;
                for (idx, ch) in inp.char_indices() {
                    if taken == count {
                        break;
                    }
                    end = idx + ch.len_utf8();
                    taken += 1;
                }
                if taken < count {
                    break;
                }
                if !suppress {
                    results.push(VlcScanValue::String(inp[..end].to_owned()));
                }
                inp = &inp[end..];
            }
            b's' => {
                inp = skip_ws(inp);
                if inp.is_empty() {
                    break;
                }
                let max_bytes = width.unwrap_or(inp.len());
                let mut end = 0usize;
                for (idx, ch) in inp.char_indices() {
                    if ch.is_ascii_whitespace() || idx >= max_bytes {
                        break;
                    }
                    let next_end = idx + ch.len_utf8();
                    if next_end > max_bytes {
                        break;
                    }
                    end = next_end;
                }
                if end == 0 {
                    break;
                }
                if !suppress {
                    results.push(VlcScanValue::String(inp[..end].to_owned()));
                }
                inp = &inp[end..];
            }
            b'd' | b'i' | b'u' | b'o' | b'x' | b'X' => {
                inp = skip_ws(inp);
                let (base, signed) = match spec {
                    b'd' => (10, true),
                    b'i' => (0, true),
                    b'u' => (10, false),
                    b'o' => (8, false),
                    b'x' | b'X' => (16, false),
                    _ => unreachable!(),
                };
                let Some((sval, uval, consumed)) = parse_c_int_token(inp, base, signed, width) else {
                    break;
                };
                if !suppress {
                    if signed {
                        results.push(VlcScanValue::Int(sval));
                    } else {
                        results.push(VlcScanValue::Uint(uval));
                    }
                }
                inp = &inp[consumed..];
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                inp = skip_ws(inp);
                let slice = match width {
                    Some(w) if w < inp.len() => {
                        let mut end = w;
                        while !inp.is_char_boundary(end) {
                            end -= 1;
                        }
                        &inp[..end]
                    }
                    _ => inp,
                };
                let (val, rest) = vlc_strtod_c(slice);
                let consumed = slice.len() - rest.len();
                if consumed == 0 {
                    break;
                }
                if !suppress {
                    results.push(VlcScanValue::Float(val));
                }
                inp = &inp[consumed..];
            }
            _ => break,
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_decode_validation_and_ensure() {
        let mut cp = 0u32;
        assert_eq!(vlc_towc(b"", &mut cp), 0);
        assert_eq!(cp, 0);
        assert_eq!(vlc_towc(b"\0abc", &mut cp), 0);
        assert_eq!(vlc_towc(b"A", &mut cp), 1);
        assert_eq!(cp, b'A' as u32);
        assert_eq!(vlc_towc("€".as_bytes(), &mut cp), 3);
        assert_eq!(cp, 0x20AC);
        assert_eq!(vlc_towc("🎵".as_bytes(), &mut cp), 4);
        assert_eq!(cp, 0x1F3B5);

        // Overlong 2-byte encoding of 'A' (0xC1 0x81) and UTF-16 surrogate (U+D800 = ED A0 80)
        assert_eq!(vlc_towc(&[0xC1, 0x81], &mut cp), -1);
        assert_eq!(vlc_towc(&[0xED, 0xA0, 0x80], &mut cp), -1);
        assert_eq!(vlc_towc(&[0xF4, 0x90, 0x80, 0x80], &mut cp), -1); // > U+10FFFF

        assert_eq!(is_utf8(b"hello \xE2\x82\xAC\0bad\xFF"), Some("hello €"));
        assert_eq!(is_utf8(b"bad\xFFseq"), None);
        assert_eq!(is_ascii(b"ABC\x1F\0"), Some("ABC\x1F"));
        assert_eq!(is_ascii(b"ABC\x80"), None);

        let mut buf = *b"ok\xFF!\0";
        assert!(!ensure_utf8(&mut buf));
        assert_eq!(&buf, b"ok?!\0");
        assert!(ensure_utf8(&mut buf));
    }

    #[test]
    fn charset_iconv_latin1_and_wide() {
        let latin = b"Caf\xE9 \xA310\0ignored";
        assert_eq!(from_latin1(latin), "Café £10");
        assert_eq!(from_charset("ISO-8859-1", b"Caf\xE9").unwrap(), "Café");
        assert_eq!(from_charset("ISO-8859-15", b"\xA4100 \xBC").unwrap(), "€100 Œ");
        assert_eq!(from_ansi(b"\x80\x96\x99").unwrap(), "€–™");
        assert_eq!(from_ansi(b"\x80\x93\x99").unwrap(), "€“™");
        assert_eq!(to_ansi("€–™").unwrap(), vec![0x80, 0x96, 0x99]);

        let utf16_encoded = to_charset("UTF-16", "VLC 🎬").unwrap();
        assert_eq!(from_charset("UTF-16", &utf16_encoded).unwrap(), "VLC 🎬");

        let wide = to_wide("VLC 🎬");
        assert_eq!(*wide.last().unwrap(), 0);
        assert_eq!(from_wide(&wide).unwrap(), "VLC 🎬");

        let mut cd = vlc_iconv_open("UTF-8", "UTF-16LE").unwrap();
        let utf16 = [0x61, 0x00, 0xAC, 0x20];
        let mut out = [0u8; 16];
        let (consumed, written) = vlc_iconv(&mut cd, &utf16, &mut out).unwrap();
        assert_eq!((consumed, written), (4, 4));
        assert_eq!(&out[..written], "a€".as_bytes());
        assert_eq!(vlc_iconv_close(cd), 0);
    }

    #[test]
    fn strcasestr_unicode_matching() {
        let hay = "MediaStrike: ÄÖÜ VLC Player";
        assert_eq!(vlc_strcasestr(hay, "äöü vlc"), Some("ÄÖÜ VLC Player"));
        assert_eq!(vlc_strcasestr(hay, ""), Some(hay));
        assert_eq!(vlc_strcasestr(hay, "missing"), None);

        let raw = b"Stream \xC3\x84\xC3\x96\0tail";
        assert_eq!(vlc_strcasestr_bytes(raw, b"\xC3\xA4\xC3\xB6"), Some(&raw[7..]));
        assert_eq!(vlc_strcasestr_bytes(raw, b"\xFF"), None);
    }

    #[test]
    fn c_locale_parse_and_format() {
        let (v, rest) = vlc_strtod_c("  -12.5e2px");
        assert!((v + 1250.0).abs() < 1e-12);
        assert_eq!(rest, "px");

        let (v_hex, rest_hex) = vlc_strtod_c("0x1.8p3!");
        assert!((v_hex - 12.0).abs() < 1e-12);
        assert_eq!(rest_hex, "!");

        let (v_bad_hex, rest_bad_hex) = vlc_strtod_c("0xyz");
        assert_eq!(v_bad_hex, 0.0);
        assert_eq!(rest_bad_hex, "xyz");

        let (v_bad_exp, rest_bad_exp) = vlc_strtod_c("3.5e+z");
        assert_eq!(v_bad_exp, 3.5);
        assert_eq!(rest_bad_exp, "e+z");

        let (vf, rf) = vlc_strtof_c("+infin");
        assert!(vf.is_infinite() && vf.is_sign_positive());
        assert_eq!(rf, "in");

        assert_eq!(vlc_atof_c("3,14"), 3.0);
        assert_eq!(vlc_asprintf_c(format_args!("{:.2}", 3.5)), "3.50");

        let mut sink = Vec::new();
        let written = vlc_fprintf_c(&mut sink, format_args!("fps={:.3}", 29.97)).unwrap();
        assert_eq!(written, sink.len());
        assert_eq!(sink, b"fps=29.970");

        let scanned = vlc_sscanf_c("42 0x1F -3.25 hello", "%d %x %lf %s");
        assert_eq!(
            scanned,
            vec![
                VlcScanValue::Int(42),
                VlcScanValue::Uint(0x1F),
                VlcScanValue::Float(-3.25),
                VlcScanValue::String("hello".to_owned()),
            ]
        );
    }
}
