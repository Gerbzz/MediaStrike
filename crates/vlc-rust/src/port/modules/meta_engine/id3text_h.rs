//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/ID3Text.h` — ID3v2 Text Helper.
//!
//! Upstream provenance:
//! - Original file: `modules/meta_engine/ID3Text.h`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// ISO-8859-1 text encoding byte in ID3v2 frames (`ID3_ENCODING_ISO_8859_1`).
pub const ID3_ENCODING_ISO_8859_1: u8 = 0x00;

/// UTF-16 with BOM text encoding byte in ID3v2 frames (`ID3_ENCODING_UTF16`).
pub const ID3_ENCODING_UTF16: u8 = 0x01;

/// UTF-16BE without BOM text encoding byte in ID3v2.4 frames (`ID3_ENCODING_UTF16BE`).
pub const ID3_ENCODING_UTF16BE: u8 = 0x02;

/// UTF-8 text encoding byte in ID3v2.4 frames (`ID3_ENCODING_UTF8`).
pub const ID3_ENCODING_UTF8: u8 = 0x03;

/// Text encoding byte of ID3v2 frames.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Id3Encoding {
    /// ISO-8859-1 (`0x00`).
    Iso8859_1 = ID3_ENCODING_ISO_8859_1,
    /// UTF-16 with BOM (`0x01`).
    Utf16 = ID3_ENCODING_UTF16,
    /// UTF-16BE without BOM, ID3v2.4 (`0x02`).
    Utf16Be = ID3_ENCODING_UTF16BE,
    /// UTF-8, ID3v2.4 (`0x03`).
    Utf8 = ID3_ENCODING_UTF8,
}

impl Id3Encoding {
    /// Converts a raw ID3v2 encoding byte into [`Id3Encoding`], returning `None` if unknown.
    #[inline]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            ID3_ENCODING_ISO_8859_1 => Some(Self::Iso8859_1),
            ID3_ENCODING_UTF16 => Some(Self::Utf16),
            ID3_ENCODING_UTF16BE => Some(Self::Utf16Be),
            ID3_ENCODING_UTF8 => Some(Self::Utf8),
            _ => None,
        }
    }

    /// Returns the raw ID3v2 encoding byte.
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the size in bytes of the string NUL terminator for this encoding.
    #[inline]
    pub const fn terminator_size(self) -> usize {
        id3_text_terminator_size(self as u8)
    }
}

impl TryFrom<u8> for Id3Encoding {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_byte(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown ID3v2 text encoding byte: 0x{value:02x}"))
        })
    }
}

/// Decodes UTF-16 bytes (stopping at the first `0x0000` code unit) into a UTF-8 [`String`].
fn decode_utf16_bytes(bytes: &[u8], little_endian: bool) -> Option<String> {
    if bytes.len() % 2 != 0 {
        return None;
    }

    let units = bytes
        .chunks_exact(2)
        .map(|chunk| {
            if little_endian {
                u16::from_le_bytes([chunk[0], chunk[1]])
            } else {
                u16::from_be_bytes([chunk[0], chunk[1]])
            }
        })
        .take_while(|&unit| unit != 0);

    char::decode_utf16(units).collect::<Result<String, _>>().ok()
}

/// Converts an ID3v2 text payload `buf` using the specified `charset` byte into a UTF-8 [`String`].
///
/// Mirrors `ID3TextConv` from `modules/meta_engine/ID3Text.h`:
/// - Returns `None` if `buf` is empty, `charset > ID3_ENCODING_UTF8`, or decoding fails.
/// - Stops at the first NUL terminator (`0x00` for 1-byte encodings, `0x0000` for UTF-16).
pub fn id3_text_conv(buf: &[u8], charset: u8) -> Option<String> {
    if buf.is_empty() {
        return None;
    }

    match Id3Encoding::from_byte(charset)? {
        Id3Encoding::Iso8859_1 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            Some(buf[..end].iter().map(|&b| char::from(b)).collect())
        }
        Id3Encoding::Utf16 => {
            if buf.len() % 2 != 0 {
                return None;
            }
            let (little_endian, payload) = match buf {
                [0xFF, 0xFE, rest @ ..] => (true, rest),
                [0xFE, 0xFF, rest @ ..] => (false, rest),
                _ => (false, buf),
            };
            decode_utf16_bytes(payload, little_endian)
        }
        Id3Encoding::Utf16Be => decode_utf16_bytes(buf, false),
        Id3Encoding::Utf8 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            std::str::from_utf8(&buf[..end]).ok().map(str::to_owned)
        }
    }
}

/// Converts an ID3v2 text frame buffer whose first byte specifies the text encoding.
///
/// Mirrors `ID3TextConvert` from `modules/meta_engine/ID3Text.h`:
/// returns `None` if `buf` is empty (or contains only the encoding byte) or conversion fails.
#[inline]
pub fn id3_text_convert(buf: &[u8]) -> Option<String> {
    let (&charset, payload) = buf.split_first()?;
    id3_text_conv(payload, charset)
}

/// Returns the size in bytes of the string terminator for `charset`.
///
/// Mirrors `ID3TextTerminatorSize`: UTF-16 strings end with a 2-byte null code unit (`2`);
/// ISO-8859-1 and UTF-8 strings end with a single NUL byte (`1`).
#[inline]
pub const fn id3_text_terminator_size(charset: u8) -> usize {
    if charset == ID3_ENCODING_UTF16 || charset == ID3_ENCODING_UTF16BE {
        2
    } else {
        1
    }
}

/// Returns the byte length of the first string in `buf` excluding its terminator,
/// or `None` if the buffer is not terminated.
///
/// Mirrors `ID3TextLength` from `modules/meta_engine/ID3Text.h` (where `-1` maps to `None`).
#[inline]
pub fn id3_text_length(buf: &[u8], charset: u8) -> Option<usize> {
    if id3_text_terminator_size(charset) == 2 {
        let mut i = 0;
        while i + 1 < buf.len() {
            if u16::from_be_bytes([buf[i], buf[i + 1]]) == 0 {
                return Some(i);
            }
            i += 2;
        }
        None
    } else {
        buf.iter().position(|&b| b == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoding_constants_and_terminator_size() {
        assert_eq!(Id3Encoding::try_from(0x00), Ok(Id3Encoding::Iso8859_1));
        assert_eq!(Id3Encoding::try_from(0x01), Ok(Id3Encoding::Utf16));
        assert_eq!(Id3Encoding::try_from(0x02), Ok(Id3Encoding::Utf16Be));
        assert_eq!(Id3Encoding::try_from(0x03), Ok(Id3Encoding::Utf8));
        assert!(Id3Encoding::try_from(0x04).is_err());

        assert_eq!(id3_text_terminator_size(ID3_ENCODING_ISO_8859_1), 1);
        assert_eq!(id3_text_terminator_size(ID3_ENCODING_UTF16), 2);
        assert_eq!(id3_text_terminator_size(ID3_ENCODING_UTF16BE), 2);
        assert_eq!(id3_text_terminator_size(ID3_ENCODING_UTF8), 1);
        assert_eq!(Id3Encoding::Utf16.terminator_size(), 2);
    }

    #[test]
    fn text_conv_supported_charsets() {
        // ISO-8859-1 with Latin-1 accent and trailing NUL
        assert_eq!(
            id3_text_conv(b"Caf\xE9\x00extra", ID3_ENCODING_ISO_8859_1).as_deref(),
            Some("Café")
        );

        // UTF-8 without and with NUL terminator
        assert_eq!(
            id3_text_conv("VLC \u{1F3B5}".as_bytes(), ID3_ENCODING_UTF8).as_deref(),
            Some("VLC \u{1F3B5}")
        );
        assert_eq!(
            id3_text_conv(b"Hello\x00World", ID3_ENCODING_UTF8).as_deref(),
            Some("Hello")
        );

        // UTF-16 with LE BOM + NUL terminator
        let utf16_le = [0xFF, 0xFE, b'H', 0x00, b'i', 0x00, 0x00, 0x00];
        assert_eq!(
            id3_text_conv(&utf16_le, ID3_ENCODING_UTF16).as_deref(),
            Some("Hi")
        );

        // UTF-16 with BE BOM
        let utf16_be_bom = [0xFE, 0xFF, 0x00, b'A', 0x00, b'B'];
        assert_eq!(
            id3_text_conv(&utf16_be_bom, ID3_ENCODING_UTF16).as_deref(),
            Some("AB")
        );

        // UTF-16BE without BOM including surrogate pair (U+1F3B5 = D83C DFB5)
        let utf16_be = [0xD8, 0x3C, 0xDF, 0xB5, 0x00, 0x00];
        assert_eq!(
            id3_text_conv(&utf16_be, ID3_ENCODING_UTF16BE).as_deref(),
            Some("\u{1F3B5}")
        );
    }

    #[test]
    fn text_conv_error_and_empty_cases() {
        assert_eq!(id3_text_conv(&[], ID3_ENCODING_UTF8), None);
        assert_eq!(id3_text_conv(b"abc", 0x04), None);
        // Odd byte count is invalid UTF-16
        assert_eq!(id3_text_conv(&[0xFF, 0xFE, b'A'], ID3_ENCODING_UTF16), None);
        assert_eq!(id3_text_conv(&[0x00], ID3_ENCODING_UTF16BE), None);
        // Unpaired high surrogate
        assert_eq!(id3_text_conv(&[0xD8, 0x00], ID3_ENCODING_UTF16BE), None);
        // Invalid UTF-8
        assert_eq!(id3_text_conv(&[0xFF, 0xFE], ID3_ENCODING_UTF8), None);
        // BOM-only UTF-16 decodes to empty string
        assert_eq!(
            id3_text_conv(&[0xFF, 0xFE], ID3_ENCODING_UTF16).as_deref(),
            Some("")
        );
    }

    #[test]
    fn text_convert_with_encoding_prefix() {
        assert_eq!(id3_text_convert(&[]), None);
        assert_eq!(id3_text_convert(&[ID3_ENCODING_UTF8]), None);
        assert_eq!(
            id3_text_convert(&[ID3_ENCODING_ISO_8859_1, 0xA9, b' ', b'V', b'L', b'C']).as_deref(),
            Some("© VLC")
        );
        assert_eq!(
            id3_text_convert(&[ID3_ENCODING_UTF8, b'T', b'r', b'a', b'c', b'k', 0x00]).as_deref(),
            Some("Track")
        );
    }

    #[test]
    fn text_length_handles_terminators_and_alignment() {
        // 1-byte terminator
        assert_eq!(id3_text_length(b"abc\x00def", ID3_ENCODING_ISO_8859_1), Some(3));
        assert_eq!(id3_text_length(b"abcdef", ID3_ENCODING_UTF8), None);
        assert_eq!(id3_text_length(b"\x00", ID3_ENCODING_UTF8), Some(0));

        // 2-byte terminator aligned vs misaligned zero bytes
        assert_eq!(
            id3_text_length(&[0x00, b'A', 0x00, b'B', 0x00, 0x00], ID3_ENCODING_UTF16BE),
            Some(4)
        );
        // [0x41, 0x00] and [0x00, 0x42]: zero bytes are in separate 2-byte code units
        assert_eq!(
            id3_text_length(&[b'A', 0x00, 0x00, b'B'], ID3_ENCODING_UTF16),
            None
        );
        // Trailing single byte cannot form a 2-byte terminator
        assert_eq!(
            id3_text_length(&[0x00, b'A', 0x00], ID3_ENCODING_UTF16BE),
            None
        );
    }
}
