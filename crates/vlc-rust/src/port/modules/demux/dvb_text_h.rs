//! Pure-Rust port of `videolan/vlc` `modules/demux/dvb-text.h`.
//!
//! Upstream copyright (C) 2007-2011 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Converts DVB Service Information (SI / EIT) text items to UTF-8 according to
//! ETSI EN 300 468 Annex A (referred to in the upstream comment as EN 800 486).

use crate::prelude::*;

/// Character encoding selected by a DVB SI text item header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DvbTextEncoding {
    /// Default DVB Latin alphabet (`ISO_6937`, EN 300 468 Annex A).
    Iso6937,
    /// `ISO_8859-<part>` where `part` is in `1..=11` or `13..=15`.
    Iso8859(u8),
    /// Big-endian UCS-2 / UTF-16 BMP (`UCS-2BE`, selector `0x11` or `0x14`).
    Ucs2Be,
    /// Korean KS X 1001 interpreted as `EUC-KR` (selector `0x12`).
    EucKr,
    /// Simplified Chinese `GB2312` (selector `0x13`).
    Gb2312,
    /// `UTF-8` (selector `0x15`).
    Utf8,
}

impl DvbTextEncoding {
    /// Returns the canonical charset name matching upstream `vlc_from_EIT`.
    pub fn charset_name(self) -> &'static str {
        match self {
            Self::Iso6937 => "ISO_6937",
            Self::Iso8859(1) => "ISO_8859-1",
            Self::Iso8859(2) => "ISO_8859-2",
            Self::Iso8859(3) => "ISO_8859-3",
            Self::Iso8859(4) => "ISO_8859-4",
            Self::Iso8859(5) => "ISO_8859-5",
            Self::Iso8859(6) => "ISO_8859-6",
            Self::Iso8859(7) => "ISO_8859-7",
            Self::Iso8859(8) => "ISO_8859-8",
            Self::Iso8859(9) => "ISO_8859-9",
            Self::Iso8859(10) => "ISO_8859-10",
            Self::Iso8859(11) => "ISO_8859-11",
            Self::Iso8859(13) => "ISO_8859-13",
            Self::Iso8859(14) => "ISO_8859-14",
            Self::Iso8859(15) => "ISO_8859-15",
            Self::Iso8859(_) => "ISO_8859-1",
            Self::Ucs2Be => "UCS-2BE",
            Self::EucKr => "EUC-KR",
            Self::Gb2312 => "GB2312",
            Self::Utf8 => "UTF-8",
        }
    }
}

/// Parsed DVB SI text encoding prefix and byte offset of the text payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DvbTextHeader {
    pub encoding: DvbTextEncoding,
    pub payload_offset: usize,
}

/// Parses the DVB SI character-coding table prefix bytes per EN 300 468 Annex A.
///
/// Returns `None` if `buf` is empty, truncated for a multi-byte prefix, or uses
/// a reserved/unsupported encoding code.
pub fn parse_dvb_text_encoding(buf: &[u8]) -> Option<DvbTextHeader> {
    let &c = buf.first()?;

    if c >= 0x20 {
        return Some(DvbTextHeader {
            encoding: DvbTextEncoding::Iso6937,
            payload_offset: 0,
        });
    }

    // 1-7, 9-11 -> ISO 8859-(c + 4) (bitmask 0x0EFE).
    if ((1u32 << c) & 0x0EFE) != 0 {
        return Some(DvbTextHeader {
            encoding: DvbTextEncoding::Iso8859(4 + c),
            payload_offset: 1,
        });
    }

    match c {
        0x10 => {
            if buf.len() < 3 || buf[1] != 0x00 {
                return None;
            }
            let part = buf[2];
            // 1-11, 13-15 -> ISO 8859-(part) (bitmask 0xEFFE).
            if part < 16 && ((1u32 << part) & 0xEFFE) != 0 {
                Some(DvbTextHeader {
                    encoding: DvbTextEncoding::Iso8859(part),
                    payload_offset: 3,
                })
            } else {
                None
            }
        }
        0x11 | 0x14 => Some(DvbTextHeader {
            encoding: DvbTextEncoding::Ucs2Be,
            payload_offset: 1,
        }),
        0x12 => Some(DvbTextHeader {
            encoding: DvbTextEncoding::EucKr,
            payload_offset: 1,
        }),
        0x13 => Some(DvbTextHeader {
            encoding: DvbTextEncoding::Gb2312,
            payload_offset: 1,
        }),
        0x15 => Some(DvbTextHeader {
            encoding: DvbTextEncoding::Utf8,
            payload_offset: 1,
        }),
        _ => None,
    }
}

/// Converts a DVB SI text item to UTF-8.
///
/// Direct Rust equivalent of `vlc_from_EIT(const void *buf, size_t length)` in
/// `modules/demux/dvb-text.h`. Returns `None` on empty input or invalid header.
pub fn vlc_from_eit(buf: &[u8]) -> Option<String> {
    let header = parse_dvb_text_encoding(buf)?;
    let payload = &buf[header.payload_offset..];
    let decoded = decode_dvb_text_payload(header.encoding, payload);
    Some(normalize_dvb_control_codes(&decoded))
}

/// Result-returning wrapper around [`vlc_from_eit`].
pub fn vlc_from_eit_result(buf: &[u8]) -> VlcResult<String> {
    vlc_from_eit(buf).ok_or_else(|| {
        VlcError::InvalidArg("empty or invalid DVB EIT text encoding header".to_string())
    })
}

/// Decodes a DVB text payload using the selected [`DvbTextEncoding`].
///
/// Falls back to UTF-8 sanitization (`ensure_utf8`) for unmapped multi-byte
/// CJK codepages (`EUC-KR` / `GB2312`) when no external iconv table is present,
/// mirroring the `FromCharset` -> `EnsureUTF8` fallback in `dvb-text.h`.
pub fn decode_dvb_text_payload(encoding: DvbTextEncoding, payload: &[u8]) -> String {
    match encoding {
        DvbTextEncoding::Iso6937 => decode_iso_6937(payload),
        DvbTextEncoding::Iso8859(part) => decode_iso_8859(part, payload),
        DvbTextEncoding::Ucs2Be => decode_ucs2_be(payload),
        DvbTextEncoding::Utf8 | DvbTextEncoding::EucKr | DvbTextEncoding::Gb2312 => {
            ensure_utf8(payload)
        }
    }
}

/// Normalizes DVB SI control codes and private-use-area codes in decoded UTF-8.
///
/// Ports the two post-processing loops in `vlc_from_EIT`:
/// - `U+008A` (`0xC2 0x8A`) -> `"\r\n"`
/// - `U+0086` / `U+0087` (`0xC2 0x86` / `0xC2 0x87`) -> stripped (emphasis)
/// - `U+E08A` (`0xEE 0x82 0x8A`) -> `"\r\r\n"` (3-byte in-place replacement in upstream)
/// - `U+E086` / `U+E087` (`0xEE 0x82 0x86` / `0xEE 0x82 0x87`) -> stripped (PUA emphasis)
pub fn normalize_dvb_control_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{008A}' => out.push_str("\r\n"),
            '\u{0086}' | '\u{0087}' => {}
            '\u{E08A}' => out.push_str("\r\r\n"),
            '\u{E086}' | '\u{E087}' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn ensure_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_ucs2_be(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
    let mut out: String = char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();
    if bytes.len() % 2 != 0 {
        out.push(char::REPLACEMENT_CHARACTER);
    }
    out
}

fn decode_iso_8859(part: u8, bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0xA0 {
            out.push(b as char);
        } else {
            out.push(map_iso_8859_upper(part, b));
        }
    }
    out
}

fn map_iso_8859_upper(part: u8, b: u8) -> char {
    let idx = (b - 0xA0) as usize;
    let code: u16 = match part {
        1 => b as u16,
        2 => ISO_8859_2[idx],
        3 => ISO_8859_3[idx],
        4 => ISO_8859_4[idx],
        5 => map_iso_8859_5(b),
        6 => map_iso_8859_6(b),
        7 => ISO_8859_7[idx],
        8 => map_iso_8859_8(b),
        9 => match b {
            0xD0 => 0x011E,
            0xDD => 0x0130,
            0xDE => 0x015E,
            0xF0 => 0x011F,
            0xFD => 0x0131,
            0xFE => 0x015F,
            _ => b as u16,
        },
        10 => ISO_8859_10[idx],
        11 => map_iso_8859_11(b),
        13 => ISO_8859_13[idx],
        14 => ISO_8859_14[idx],
        15 => match b {
            0xA4 => 0x20AC,
            0xA6 => 0x0160,
            0xA8 => 0x0161,
            0xB4 => 0x017D,
            0xB8 => 0x017E,
            0xBC => 0x0152,
            0xBD => 0x0153,
            0xBE => 0x0178,
            _ => b as u16,
        },
        _ => b as u16,
    };
    char::from_u32(code as u32).unwrap_or(char::REPLACEMENT_CHARACTER)
}

fn map_iso_8859_5(b: u8) -> u16 {
    match b {
        0xA0 => 0x00A0,
        0xA1..=0xAC => 0x0401 + (b - 0xA1) as u16,
        0xAD => 0x00AD,
        0xAE..=0xEF => 0x040E + (b - 0xAE) as u16,
        0xF0 => 0x2116,
        0xF1..=0xFC => 0x0451 + (b - 0xF1) as u16,
        0xFD => 0x00A7,
        0xFE => 0x045E,
        0xFF => 0x045F,
        _ => 0xFFFD,
    }
}

fn map_iso_8859_6(b: u8) -> u16 {
    match b {
        0xA0 => 0x00A0,
        0xA4 => 0x00A4,
        0xAC => 0x060C,
        0xAD => 0x00AD,
        0xBB => 0x061B,
        0xBF => 0x061F,
        0xC1..=0xDA => 0x0621 + (b - 0xC1) as u16,
        0xE0..=0xF2 => 0x0640 + (b - 0xE0) as u16,
        _ => 0xFFFD,
    }
}

fn map_iso_8859_8(b: u8) -> u16 {
    match b {
        0xA0 => 0x00A0,
        0xA2..=0xA9 => b as u16,
        0xAA => 0x00D7,
        0xAB..=0xB9 => b as u16,
        0xBA => 0x00F7,
        0xBB..=0xBE => b as u16,
        0xDF => 0x2017,
        0xE0..=0xFA => 0x05D0 + (b - 0xE0) as u16,
        0xFD => 0x200E,
        0xFE => 0x200F,
        _ => 0xFFFD,
    }
}

fn map_iso_8859_11(b: u8) -> u16 {
    match b {
        0xA0 => 0x00A0,
        0xA1..=0xDA => 0x0E01 + (b - 0xA1) as u16,
        0xDF..=0xFB => 0x0E3F + (b - 0xDF) as u16,
        _ => 0xFFFD,
    }
}

fn decode_iso_6937(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b < 0xA0 {
            out.push(b as char);
            i += 1;
            continue;
        }
        if (0xC1..=0xCF).contains(&b) {
            if i + 1 < bytes.len() {
                let next = bytes[i + 1];
                if let Some(composed) = compose_iso_6937(b, next) {
                    out.push(composed);
                    i += 2;
                    continue;
                }
            }
            if let Some(standalone) = iso_6937_diacritic_fallback(b) {
                out.push(standalone);
            } else {
                out.push(char::REPLACEMENT_CHARACTER);
            }
            i += 1;
            continue;
        }
        let code = ISO_6937_UPPER[(b - 0xA0) as usize];
        out.push(char::from_u32(code as u32).unwrap_or(char::REPLACEMENT_CHARACTER));
        i += 1;
    }
    out
}

fn iso_6937_diacritic_fallback(prefix: u8) -> Option<char> {
    let ch = match prefix {
        0xC1 => '`',
        0xC2 => '\u{00B4}',
        0xC3 => '^',
        0xC4 => '~',
        0xC5 => '\u{00AF}',
        0xC6 => '\u{02D8}',
        0xC7 => '\u{02D9}',
        0xC8 => '\u{00A8}',
        0xCA => '\u{02DA}',
        0xCB => '\u{00B8}',
        0xCD => '\u{02DD}',
        0xCE => '\u{02DB}',
        0xCF => '\u{02C7}',
        _ => return None,
    };
    Some(ch)
}

fn compose_iso_6937(prefix: u8, base: u8) -> Option<char> {
    if base == b' ' {
        return iso_6937_diacritic_fallback(prefix);
    }
    let ch = match (prefix, base) {
        // 0xC1: grave
        (0xC1, b'A') => 'À',
        (0xC1, b'E') => 'È',
        (0xC1, b'I') => 'Ì',
        (0xC1, b'O') => 'Ò',
        (0xC1, b'U') => 'Ù',
        (0xC1, b'a') => 'à',
        (0xC1, b'e') => 'è',
        (0xC1, b'i') => 'ì',
        (0xC1, b'o') => 'ò',
        (0xC1, b'u') => 'ù',
        // 0xC2: acute
        (0xC2, b'A') => 'Á',
        (0xC2, b'C') => 'Ć',
        (0xC2, b'E') => 'É',
        (0xC2, b'I') => 'Í',
        (0xC2, b'L') => 'Ĺ',
        (0xC2, b'N') => 'Ń',
        (0xC2, b'O') => 'Ó',
        (0xC2, b'R') => 'Ŕ',
        (0xC2, b'S') => 'Ś',
        (0xC2, b'U') => 'Ú',
        (0xC2, b'Y') => 'Ý',
        (0xC2, b'Z') => 'Ź',
        (0xC2, b'a') => 'á',
        (0xC2, b'c') => 'ć',
        (0xC2, b'e') => 'é',
        (0xC2, b'g') => 'ģ',
        (0xC2, b'i') => 'í',
        (0xC2, b'l') => 'ĺ',
        (0xC2, b'n') => 'ń',
        (0xC2, b'o') => 'ó',
        (0xC2, b'r') => 'ŕ',
        (0xC2, b's') => 'ś',
        (0xC2, b'u') => 'ú',
        (0xC2, b'y') => 'ý',
        (0xC2, b'z') => 'ź',
        // 0xC3: circumflex
        (0xC3, b'A') => 'Â',
        (0xC3, b'C') => 'Ĉ',
        (0xC3, b'E') => 'Ê',
        (0xC3, b'G') => 'Ĝ',
        (0xC3, b'H') => 'Ĥ',
        (0xC3, b'I') => 'Î',
        (0xC3, b'J') => 'Ĵ',
        (0xC3, b'O') => 'Ô',
        (0xC3, b'S') => 'Ŝ',
        (0xC3, b'U') => 'Û',
        (0xC3, b'W') => 'Ŵ',
        (0xC3, b'Y') => 'Ŷ',
        (0xC3, b'a') => 'â',
        (0xC3, b'c') => 'ĉ',
        (0xC3, b'e') => 'ê',
        (0xC3, b'g') => 'ĝ',
        (0xC3, b'h') => 'ĥ',
        (0xC3, b'i') => 'î',
        (0xC3, b'j') => 'ĵ',
        (0xC3, b'o') => 'ô',
        (0xC3, b's') => 'ŝ',
        (0xC3, b'u') => 'û',
        (0xC3, b'w') => 'ŵ',
        (0xC3, b'y') => 'ŷ',
        // 0xC4: tilde
        (0xC4, b'A') => 'Ã',
        (0xC4, b'I') => 'Ĩ',
        (0xC4, b'N') => 'Ñ',
        (0xC4, b'O') => 'Õ',
        (0xC4, b'U') => 'Ũ',
        (0xC4, b'a') => 'ã',
        (0xC4, b'i') => 'ĩ',
        (0xC4, b'n') => 'ñ',
        (0xC4, b'o') => 'õ',
        (0xC4, b'u') => 'ũ',
        // 0xC5: macron
        (0xC5, b'A') => 'Ā',
        (0xC5, b'E') => 'Ē',
        (0xC5, b'I') => 'Ī',
        (0xC5, b'O') => 'Ō',
        (0xC5, b'U') => 'Ū',
        (0xC5, b'a') => 'ā',
        (0xC5, b'e') => 'ē',
        (0xC5, b'i') => 'ī',
        (0xC5, b'o') => 'ō',
        (0xC5, b'u') => 'ū',
        // 0xC6: breve
        (0xC6, b'A') => 'Ă',
        (0xC6, b'G') => 'Ğ',
        (0xC6, b'U') => 'Ŭ',
        (0xC6, b'a') => 'ă',
        (0xC6, b'g') => 'ğ',
        (0xC6, b'u') => 'ŭ',
        // 0xC7: dot above
        (0xC7, b'C') => 'Ċ',
        (0xC7, b'E') => 'Ė',
        (0xC7, b'G') => 'Ġ',
        (0xC7, b'I') => 'İ',
        (0xC7, b'Z') => 'Ż',
        (0xC7, b'c') => 'ċ',
        (0xC7, b'e') => 'ė',
        (0xC7, b'g') => 'ġ',
        (0xC7, b'z') => 'ż',
        // 0xC8: diaeresis
        (0xC8, b'A') => 'Ä',
        (0xC8, b'E') => 'Ë',
        (0xC8, b'I') => 'Ï',
        (0xC8, b'O') => 'Ö',
        (0xC8, b'U') => 'Ü',
        (0xC8, b'Y') => 'Ÿ',
        (0xC8, b'a') => 'ä',
        (0xC8, b'e') => 'ë',
        (0xC8, b'i') => 'ï',
        (0xC8, b'o') => 'ö',
        (0xC8, b'u') => 'ü',
        (0xC8, b'y') => 'ÿ',
        // 0xCA: ring above
        (0xCA, b'A') => 'Å',
        (0xCA, b'U') => 'Ů',
        (0xCA, b'a') => 'å',
        (0xCA, b'u') => 'ů',
        // 0xCB: cedilla
        (0xCB, b'C') => 'Ç',
        (0xCB, b'G') => 'Ģ',
        (0xCB, b'K') => 'Ķ',
        (0xCB, b'L') => 'Ļ',
        (0xCB, b'N') => 'Ņ',
        (0xCB, b'R') => 'Ŗ',
        (0xCB, b'S') => 'Ş',
        (0xCB, b'T') => 'Ţ',
        (0xCB, b'c') => 'ç',
        (0xCB, b'k') => 'ķ',
        (0xCB, b'l') => 'ļ',
        (0xCB, b'n') => 'ņ',
        (0xCB, b'r') => 'ŗ',
        (0xCB, b's') => 'ş',
        (0xCB, b't') => 'ţ',
        // 0xCD: double acute
        (0xCD, b'O') => 'Ő',
        (0xCD, b'U') => 'Ű',
        (0xCD, b'o') => 'ő',
        (0xCD, b'u') => 'ű',
        // 0xCE: ogonek
        (0xCE, b'A') => 'Ą',
        (0xCE, b'E') => 'Ę',
        (0xCE, b'I') => 'Į',
        (0xCE, b'U') => 'Ų',
        (0xCE, b'a') => 'ą',
        (0xCE, b'e') => 'ę',
        (0xCE, b'i') => 'į',
        (0xCE, b'u') => 'ų',
        // 0xCF: caron
        (0xCF, b'C') => 'Č',
        (0xCF, b'D') => 'Ď',
        (0xCF, b'E') => 'Ě',
        (0xCF, b'L') => 'Ľ',
        (0xCF, b'N') => 'Ň',
        (0xCF, b'R') => 'Ř',
        (0xCF, b'S') => 'Š',
        (0xCF, b'T') => 'Ť',
        (0xCF, b'Z') => 'Ž',
        (0xCF, b'c') => 'č',
        (0xCF, b'd') => 'ď',
        (0xCF, b'e') => 'ě',
        (0xCF, b'l') => 'ľ',
        (0xCF, b'n') => 'ň',
        (0xCF, b'r') => 'ř',
        (0xCF, b's') => 'š',
        (0xCF, b't') => 'ť',
        (0xCF, b'z') => 'ž',
        _ => return None,
    };
    Some(ch)
}

#[rustfmt::skip]
const ISO_6937_UPPER: [u16; 96] = [
    0x00A0, 0x00A1, 0x00A2, 0x00A3, 0x20AC, 0x00A5, 0xFFFD, 0x00A7,
    0x00A4, 0x2018, 0x201C, 0x00AB, 0x2190, 0x2191, 0x2192, 0x2193,
    0x00B0, 0x00B1, 0x00B2, 0x00B3, 0x00D7, 0x00B5, 0x00B6, 0x00B7,
    0x00F7, 0x2019, 0x201D, 0x00BB, 0x00BC, 0x00BD, 0x00BE, 0x00BF,
    0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD,
    0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD,
    0x2015, 0x00B9, 0x00AE, 0x00A9, 0x2122, 0x266A, 0x00AC, 0x00A6,
    0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0x215B, 0x215C, 0x215D, 0x215E,
    0x2126, 0x00C6, 0x0110, 0x00AA, 0x0126, 0xFFFD, 0x0132, 0x013F,
    0x0141, 0x00D8, 0x0152, 0x00BA, 0x00DE, 0x0166, 0x014A, 0x0149,
    0x0138, 0x00E6, 0x0111, 0x00F0, 0x0127, 0x0131, 0x0133, 0x0140,
    0x0142, 0x00F8, 0x0153, 0x00DF, 0x00FE, 0x0167, 0x014B, 0x00AD,
];

#[rustfmt::skip]
const ISO_8859_2: [u16; 96] = [
    0x00A0, 0x0104, 0x02D8, 0x0141, 0x00A4, 0x013D, 0x015A, 0x00A7,
    0x00A8, 0x0160, 0x015E, 0x0164, 0x0179, 0x00AD, 0x017D, 0x017B,
    0x00B0, 0x0105, 0x02DB, 0x0142, 0x00B4, 0x013E, 0x015B, 0x02C7,
    0x00B8, 0x0161, 0x015F, 0x0165, 0x017A, 0x02DD, 0x017E, 0x017C,
    0x0154, 0x00C1, 0x00C2, 0x0102, 0x00C4, 0x0139, 0x0106, 0x00C7,
    0x010C, 0x00C9, 0x0118, 0x00CB, 0x011A, 0x00CD, 0x00CE, 0x010E,
    0x0110, 0x0143, 0x0147, 0x00D3, 0x00D4, 0x0150, 0x00D6, 0x00D7,
    0x0158, 0x016E, 0x00DA, 0x0170, 0x00DC, 0x00DD, 0x0162, 0x00DF,
    0x0155, 0x00E1, 0x00E2, 0x0103, 0x00E4, 0x013A, 0x0107, 0x00E7,
    0x010D, 0x00E9, 0x0119, 0x00EB, 0x011B, 0x00ED, 0x00EE, 0x010F,
    0x0111, 0x0144, 0x0148, 0x00F3, 0x00F4, 0x0151, 0x00F6, 0x00F7,
    0x0159, 0x016F, 0x00FA, 0x0171, 0x00FC, 0x00FD, 0x0163, 0x02D9,
];

#[rustfmt::skip]
const ISO_8859_3: [u16; 96] = [
    0x00A0, 0x0126, 0x02D8, 0x00A3, 0x00A4, 0xFFFD, 0x0124, 0x00A7,
    0x00A8, 0x0130, 0x015E, 0x011E, 0x0134, 0x00AD, 0xFFFD, 0x017B,
    0x00B0, 0x0127, 0x00B2, 0x00B3, 0x00B4, 0x00B5, 0x0125, 0x00B7,
    0x00B8, 0x0131, 0x015F, 0x011F, 0x0135, 0x00BD, 0xFFFD, 0x017C,
    0x00C0, 0x00C1, 0x00C2, 0xFFFD, 0x00C4, 0x010A, 0x0108, 0x00C7,
    0x00C8, 0x00C9, 0x00CA, 0x00CB, 0x00CC, 0x00CD, 0x00CE, 0x00CF,
    0xFFFD, 0x00D1, 0x00D2, 0x00D3, 0x00D4, 0x0120, 0x00D6, 0x00D7,
    0x011C, 0x00D9, 0x00DA, 0x00DB, 0x00DC, 0x016C, 0x015C, 0x00DF,
    0x00E0, 0x00E1, 0x00E2, 0xFFFD, 0x00E4, 0x010B, 0x0109, 0x00E7,
    0x00E8, 0x00E9, 0x00EA, 0x00EB, 0x00EC, 0x00ED, 0x00EE, 0x00EF,
    0xFFFD, 0x00F1, 0x00F2, 0x00F3, 0x00F4, 0x0121, 0x00F6, 0x00F7,
    0x011D, 0x00F9, 0x00FA, 0x00FB, 0x00FC, 0x016D, 0x015D, 0x02D9,
];

#[rustfmt::skip]
const ISO_8859_4: [u16; 96] = [
    0x00A0, 0x0104, 0x0138, 0x0156, 0x00A4, 0x0128, 0x013B, 0x00A7,
    0x00A8, 0x0160, 0x0112, 0x0122, 0x0166, 0x00AD, 0x017D, 0x00AF,
    0x00B0, 0x0105, 0x02DB, 0x0157, 0x00B4, 0x0129, 0x013C, 0x02C7,
    0x00B8, 0x0161, 0x0113, 0x0123, 0x0167, 0x014A, 0x017E, 0x014B,
    0x0100, 0x00C1, 0x00C2, 0x00C3, 0x00C4, 0x00C5, 0x00C6, 0x012E,
    0x010C, 0x00C9, 0x0118, 0x00CB, 0x0116, 0x00CD, 0x00CE, 0x012A,
    0x0110, 0x0145, 0x014C, 0x0136, 0x00D4, 0x00D5, 0x00D6, 0x00D7,
    0x00D8, 0x0172, 0x00DA, 0x00DB, 0x00DC, 0x0168, 0x016A, 0x00DF,
    0x0101, 0x00E1, 0x00E2, 0x00E3, 0x00E4, 0x00E5, 0x00E6, 0x012F,
    0x010D, 0x00E9, 0x0119, 0x00EB, 0x0117, 0x00ED, 0x00EE, 0x012B,
    0x0111, 0x0146, 0x014D, 0x0137, 0x00F4, 0x00F5, 0x00F6, 0x00F7,
    0x00F8, 0x0173, 0x00FA, 0x00FB, 0x00FC, 0x0169, 0x016B, 0x02D9,
];

#[rustfmt::skip]
const ISO_8859_7: [u16; 96] = [
    0x00A0, 0x2018, 0x2019, 0x00A3, 0x20AC, 0x20AF, 0x00A6, 0x00A7,
    0x00A8, 0x00A9, 0x037A, 0x00AB, 0x00AC, 0x00AD, 0xFFFD, 0x2015,
    0x00B0, 0x00B1, 0x00B2, 0x00B3, 0x0384, 0x0385, 0x0386, 0x00B7,
    0x0388, 0x0389, 0x038A, 0x00BB, 0x038C, 0x00BD, 0x038E, 0x038F,
    0x0390, 0x0391, 0x0392, 0x0393, 0x0394, 0x0395, 0x0396, 0x0397,
    0x0398, 0x0399, 0x039A, 0x039B, 0x039C, 0x039D, 0x039E, 0x039F,
    0x03A0, 0x03A1, 0xFFFD, 0x03A3, 0x03A4, 0x03A5, 0x03A6, 0x03A7,
    0x03A8, 0x03A9, 0x03AA, 0x03AB, 0x03AC, 0x03AD, 0x03AE, 0x03AF,
    0x03B0, 0x03B1, 0x03B2, 0x03B3, 0x03B4, 0x03B5, 0x03B6, 0x03B7,
    0x03B8, 0x03B9, 0x03BA, 0x03BB, 0x03BC, 0x03BD, 0x03BE, 0x03BF,
    0x03C0, 0x03C1, 0x03C2, 0x03C3, 0x03C4, 0x03C5, 0x03C6, 0x03C7,
    0x03C8, 0x03C9, 0x03CA, 0x03CB, 0x03CC, 0x03CD, 0x03CE, 0xFFFD,
];

#[rustfmt::skip]
const ISO_8859_10: [u16; 96] = [
    0x00A0, 0x0104, 0x0112, 0x0122, 0x012A, 0x0128, 0x0136, 0x00A7,
    0x013B, 0x0110, 0x0160, 0x0166, 0x017D, 0x00AD, 0x016A, 0x014A,
    0x00B0, 0x0105, 0x0113, 0x0123, 0x012B, 0x0129, 0x0137, 0x00B7,
    0x013C, 0x0111, 0x0161, 0x0167, 0x017E, 0x2015, 0x016B, 0x014B,
    0x0100, 0x00C1, 0x00C2, 0x00C3, 0x00C4, 0x00C5, 0x00C6, 0x012E,
    0x010C, 0x00C9, 0x0118, 0x00CB, 0x0116, 0x00CD, 0x00CE, 0x00CF,
    0x00D0, 0x0145, 0x014C, 0x00D3, 0x00D4, 0x00D5, 0x00D6, 0x0168,
    0x00D8, 0x0172, 0x00DA, 0x00DB, 0x00DC, 0x00DD, 0x00DE, 0x00DF,
    0x0101, 0x00E1, 0x00E2, 0x00E3, 0x00E4, 0x00E5, 0x00E6, 0x012F,
    0x010D, 0x00E9, 0x0119, 0x00EB, 0x0117, 0x00ED, 0x00EE, 0x00EF,
    0x00F0, 0x0146, 0x014D, 0x00F3, 0x00F4, 0x00F5, 0x00F6, 0x0169,
    0x00F8, 0x0173, 0x00FA, 0x00FB, 0x00FC, 0x00FD, 0x00FE, 0x0138,
];

#[rustfmt::skip]
const ISO_8859_13: [u16; 96] = [
    0x00A0, 0x201D, 0x00A2, 0x00A3, 0x00A4, 0x201E, 0x00A6, 0x00A7,
    0x00D8, 0x00A9, 0x0156, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x00C6,
    0x00B0, 0x00B1, 0x00B2, 0x00B3, 0x201C, 0x00B5, 0x00B6, 0x00B7,
    0x00F8, 0x00B9, 0x0157, 0x00BB, 0x00BC, 0x00BD, 0x00BE, 0x00E6,
    0x0104, 0x012E, 0x0100, 0x0106, 0x00C4, 0x00C5, 0x0118, 0x0112,
    0x010C, 0x00C9, 0x0179, 0x0116, 0x0122, 0x0136, 0x012A, 0x013B,
    0x0160, 0x0143, 0x0145, 0x00D3, 0x014C, 0x00D5, 0x00D6, 0x00D7,
    0x0172, 0x0141, 0x015A, 0x016A, 0x00DC, 0x017B, 0x017D, 0x00DF,
    0x0105, 0x012F, 0x0101, 0x0107, 0x00E4, 0x00E5, 0x0119, 0x0113,
    0x010D, 0x00E9, 0x017A, 0x0117, 0x0123, 0x0137, 0x012B, 0x013C,
    0x0161, 0x0144, 0x0146, 0x00F3, 0x014D, 0x00F5, 0x00F6, 0x00F7,
    0x0173, 0x0142, 0x015B, 0x016B, 0x00FC, 0x017C, 0x017E, 0x2019,
];

#[rustfmt::skip]
const ISO_8859_14: [u16; 96] = [
    0x00A0, 0x1E02, 0x1E03, 0x00A3, 0x010A, 0x010B, 0x1E0A, 0x00A7,
    0x1E80, 0x00A9, 0x1E82, 0x1E0B, 0x1EF2, 0x00AD, 0x00AE, 0x0178,
    0x1E1E, 0x1E1F, 0x0120, 0x0121, 0x1E40, 0x1E41, 0x00B6, 0x1E56,
    0x1E81, 0x1E57, 0x1E83, 0x1E60, 0x1EF3, 0x1E84, 0x1E85, 0x1E61,
    0x00C0, 0x00C1, 0x00C2, 0x00C3, 0x00C4, 0x00C5, 0x00C6, 0x00C7,
    0x00C8, 0x00C9, 0x00CA, 0x00CB, 0x00CC, 0x00CD, 0x00CE, 0x00CF,
    0x0174, 0x00D1, 0x00D2, 0x00D3, 0x00D4, 0x00D5, 0x00D6, 0x1E6A,
    0x00D8, 0x00D9, 0x00DA, 0x00DB, 0x00DC, 0x00DD, 0x0176, 0x00DF,
    0x00E0, 0x00E1, 0x00E2, 0x00E3, 0x00E4, 0x00E5, 0x00E6, 0x00E7,
    0x00E8, 0x00E9, 0x00EA, 0x00EB, 0x00EC, 0x00ED, 0x00EE, 0x00EF,
    0x0175, 0x00F1, 0x00F2, 0x00F3, 0x00F4, 0x00F5, 0x00F6, 0x1E6B,
    0x00F8, 0x00F9, 0x00FA, 0x00FB, 0x00FC, 0x00FD, 0x0177, 0x00FF,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_encoding_selection_matches_en300468() {
        assert_eq!(parse_dvb_text_encoding(&[]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x00]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x08]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x1F]), None);

        // Default ISO 6937 when first byte >= 0x20
        assert_eq!(
            parse_dvb_text_encoding(b"News"),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Iso6937,
                payload_offset: 0,
            })
        );

        // Single-byte ISO 8859-(c + 4) for 1..=7, 9..=11
        assert_eq!(
            parse_dvb_text_encoding(&[0x01, b'A']),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Iso8859(5),
                payload_offset: 1,
            })
        );
        assert_eq!(
            parse_dvb_text_encoding(&[0x0B, b'A']),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Iso8859(15),
                payload_offset: 1,
            })
        );

        // Three-byte 0x10 0x00 <part>
        assert_eq!(parse_dvb_text_encoding(&[0x10, 0x00]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x10, 0x01, 0x01]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x10, 0x00, 0x0C]), None);
        assert_eq!(parse_dvb_text_encoding(&[0x10, 0x00, 0x10]), None);
        assert_eq!(
            parse_dvb_text_encoding(&[0x10, 0x00, 0x0F, b'X']),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Iso8859(15),
                payload_offset: 3,
            })
        );

        // Multi-byte / Unicode selectors
        assert_eq!(
            parse_dvb_text_encoding(&[0x11, 0x00, 0x41]),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Ucs2Be,
                payload_offset: 1,
            })
        );
        assert_eq!(
            parse_dvb_text_encoding(&[0x15, b'a']),
            Some(DvbTextHeader {
                encoding: DvbTextEncoding::Utf8,
                payload_offset: 1,
            })
        );
    }

    #[test]
    fn iso_6937_diacritics_and_euro() {
        // "Café €10" in ISO 6937: C a f 0xC2 e ' ' 0xA4 1 0
        let input = [b'C', b'a', b'f', 0xC2, b'e', b' ', 0xA4, b'1', b'0'];
        assert_eq!(vlc_from_eit(&input).as_deref(), Some("Café €10"));
    }

    #[test]
    fn iso_8859_and_ucs2_be_decoding() {
        // ISO 8859-15 via 0x0B: 0xA4 -> €
        let iso15 = [0x0B, b'P', b'r', b'i', b'c', b'e', b':', b' ', 0xA4, b'5'];
        assert_eq!(vlc_from_eit(&iso15).as_deref(), Some("Price: €5"));

        // ISO 8859-1 via 0x10 0x00 0x01: 0xE9 -> é
        let iso1 = [0x10, 0x00, 0x01, b'T', b'e', b'l', 0xE9];
        assert_eq!(vlc_from_eit(&iso1).as_deref(), Some("Telé"));

        // UCS-2BE via 0x11: "Hi" + U+00E9 ("é")
        let ucs2 = [0x11, 0x00, b'H', 0x00, b'i', 0x00, 0xE9];
        assert_eq!(vlc_from_eit(&ucs2).as_deref(), Some("Hié"));
    }

    #[test]
    fn control_codes_and_pua_normalization() {
        // UTF-8 prefix 0x15 with U+0086, U+0087 emphasis and U+008A newline
        let mut utf8_ctrl = vec![0x15];
        utf8_ctrl.extend_from_slice("\u{0086}Title\u{0087}\u{008A}Line 2".as_bytes());
        assert_eq!(vlc_from_eit(&utf8_ctrl).as_deref(), Some("Title\r\nLine 2"));

        // PUA emphasis U+E086 / U+E087 and PUA CR/LF U+E08A
        let mut pua_ctrl = vec![0x15];
        pua_ctrl.extend_from_slice("\u{E086}Bold\u{E087}\u{E08A}Next".as_bytes());
        assert_eq!(vlc_from_eit(&pua_ctrl).as_deref(), Some("Bold\r\r\nNext"));

        // Error wrapper on empty input
        assert!(vlc_from_eit_result(&[]).is_err());
    }
}
