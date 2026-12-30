//! Pure-Rust port of `videolan/vlc` `modules/codec/atsc_a65.c` (and paired `atsc_a65.h` declarations).
//!
//! ATSC A/65 multiple-string and simple UTF-16BE string decoding helpers.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/atsc_a65.c`
//! - Copyright (C) 2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Offset between the GPS epoch (1980-01-06T00:00:00Z) and the Unix epoch (1970-01-01T00:00:00Z),
/// in seconds (`GPS_UTC_EPOCH_OFFSET` from `atsc_a65.h`).
pub const GPS_UTC_EPOCH_OFFSET: i64 = 315_964_800;

/// ATSC A/65 compression types (`ATSC_A65_COMPRESSION_*`).
pub const ATSC_A65_COMPRESSION_NONE: u8 = 0x00;
pub const ATSC_A65_COMPRESSION_HUFFMAN_C4C5: u8 = 0x01;
pub const ATSC_A65_COMPRESSION_HUFFMAN_C6C7: u8 = 0x02;
pub const ATSC_A65_COMPRESSION_RESERVED_FIRST: u8 = 0x03;
pub const ATSC_A65_COMPRESSION_RESERVED_LAST: u8 = 0xAF;
pub const ATSC_A65_COMPRESSION_OTHER_FIRST: u8 = 0xB0;
pub const ATSC_A65_COMPRESSION_OTHER_LAST: u8 = 0xFF;

/// ATSC A/65 character encoding modes (`ATSC_A65_MODE_*`).
pub const ATSC_A65_MODE_UNICODE_RANGE_START: u8 = 0x00;
pub const ATSC_A65_MODE_UNICODE_RANGE_END: u8 = 0x33;
pub const ATSC_A65_MODE_SCSU: u8 = 0x3E;
pub const ATSC_A65_MODE_UNICODE_UTF16: u8 = 0x3F;
pub const ATSC_A65_MODE_TAIWAN_FIRST: u8 = 0x40;
pub const ATSC_A65_MODE_TAIWAN_LAST: u8 = 0x41;
pub const ATSC_A65_MODE_SOUTH_KOREA: u8 = 0x48;
pub const ATSC_A65_MODE_OTHER_FIRST: u8 = 0xE0;
pub const ATSC_A65_MODE_OTHER_LAST: u8 = 0xFE;
pub const ATSC_A65_MODE_NOT_APPLICABLE: u8 = 0xFF;

/// Inclusive `[start, end]` pairs of reserved ATSC A/65 mode values (`ATSC_A65_MODE_RESERVED_RANGES`).
pub const ATSC_A65_MODE_RESERVED_RANGES: [u8; 12] = [
    // start, end
    0x07, 0x08,
    0x11, 0x1F,
    0x28, 0x2F,
    0x34, 0x3D,
    0x42, 0x47,
    0x49, 0xDF,
];

/// Stateful decoder handle for ATSC A/65 strings (`atsc_a65_handle_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtscA65Handle {
    lang: Option<String>,
}

impl AtscA65Handle {
    /// Creates a new ATSC A/65 decoder handle (`atsc_a65_handle_New`).
    ///
    /// A language filter is only stored if `lang` has more than 2 non-NUL bytes
    /// (matching `strnlen(psz_lang, 2 + 1) > 2` in upstream C).
    pub fn new(lang: Option<&str>) -> Self {
        let stored_lang = match lang {
            Some(s) if s.as_bytes().iter().take_while(|&&b| b != 0).take(3).count() > 2 => {
                Some(s.to_owned())
            }
            _ => None,
        };
        Self { lang: stored_lang }
    }

    /// Returns the configured ISO 639 language code filter, if any.
    pub fn lang(&self) -> Option<&str> {
        self.lang.as_deref()
    }

    /// Releases the decoder handle (`atsc_a65_handle_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Decodes an ATSC A/65 Multiple String Structure (`atsc_a65_Decode_multiple_string`).
    ///
    /// Returns `None` if `buffer` is truncated/malformed or if no matching uncompressed
    /// segments were decoded.
    pub fn decode_multiple_string(&mut self, buffer: &[u8]) -> Option<String> {
        let mut res: Option<String> = None;

        if buffer.is_empty() {
            return None;
        }

        let nb = buffer[0];
        let mut cursor = &buffer[1..];

        for _ in 0..nb {
            if cursor.len() < 4 {
                return None;
            }

            let mut skip = match &self.lang {
                Some(lang) => cursor[..3] != lang.as_bytes()[..3],
                None => false,
            };
            cursor = &cursor[3..];

            let seg = cursor[0];
            cursor = &cursor[1..];

            for _ in 0..seg {
                if cursor.len() < 3 {
                    return None;
                }

                let compression = cursor[0];
                let mode = cursor[1];
                let bytes = cursor[2] as usize;
                cursor = &cursor[3..];

                if cursor.len() < bytes {
                    return None;
                }

                if compression != ATSC_A65_COMPRESSION_NONE {
                    skip = true;
                }

                if !skip {
                    let _ = convert_encoding_set(&cursor[..bytes], &mut res, mode);
                }

                cursor = &cursor[bytes..];
            }
        }

        res
    }

    /// Decodes a raw big-endian UTF-16 byte buffer into UTF-8 (`atsc_a65_Decode_simple_UTF16_string`).
    ///
    /// Returns `None` if the buffer is empty, has an odd byte length, or contains invalid UTF-16.
    pub fn decode_simple_utf16_string(&mut self, buffer: &[u8]) -> Option<String> {
        if buffer.is_empty() || buffer.len() % 2 != 0 {
            return None;
        }

        let units = buffer
            .chunks_exact(2)
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]));

        let mut converted = String::with_capacity(buffer.len());
        for decoded in char::decode_utf16(units) {
            match decoded {
                Ok('\0') => break,
                Ok(ch) => converted.push(ch),
                Err(_) => return None,
            }
        }

        Some(converted)
    }
}

/// Expands 8-bit character bytes into 16-bit big-endian Unicode code units with `prefix`
/// as the high byte (`enlarge_to16`).
fn enlarge_to16(src: &[u8], prefix: u8) -> Option<Vec<u8>> {
    if src.is_empty() {
        return None;
    }

    let mut out = Vec::with_capacity(src.len() * 2);
    for &b in src {
        out.push(prefix);
        out.push(b);
    }
    Some(out)
}

/// Returns `true` if `mode` falls inside any reserved ATSC A/65 mode range.
fn is_reserved_mode(mode: u8) -> bool {
    ATSC_A65_MODE_RESERVED_RANGES
        .chunks_exact(2)
        .any(|range| mode >= range[0] && mode <= range[1])
}

/// Converts a single ATSC A/65 string segment using `mode` and appends it to `merged`
/// (`convert_encoding_set`).
fn convert_encoding_set(src: &[u8], merged: &mut Option<String>, mode: u8) -> bool {
    if src.is_empty() || is_reserved_mode(mode) {
        return false;
    }

    if mode <= ATSC_A65_MODE_UNICODE_RANGE_END {
        let Some(utf16be) = enlarge_to16(src, mode) else {
            return false;
        };

        let units = utf16be
            .chunks_exact(2)
            .map(|chunk| u16::from_be_bytes([chunk[0], chunk[1]]));

        let mut segment = String::with_capacity(src.len() * 3);
        for decoded in char::decode_utf16(units) {
            match decoded {
                Ok(ch) => segment.push(ch),
                Err(_) => return false,
            }
        }

        let target = merged.get_or_insert_with(String::new);
        target.push_str(&segment);
        true
    } else {
        // Unsupported encodings (SCSU, UTF-16, Taiwan, South Korea, etc.)
        false
    }
}

/// Creates a new ATSC A/65 handle (`atsc_a65_handle_New`).
pub fn atsc_a65_handle_new(lang: Option<&str>) -> AtscA65Handle {
    AtscA65Handle::new(lang)
}

/// Releases an ATSC A/65 handle (`atsc_a65_handle_Release`).
pub fn atsc_a65_handle_release(handle: AtscA65Handle) {
    handle.release();
}

/// Decodes an ATSC A/65 Multiple String Structure (`atsc_a65_Decode_multiple_string`).
pub fn atsc_a65_decode_multiple_string(
    handle: &mut AtscA65Handle,
    buffer: &[u8],
) -> Option<String> {
    handle.decode_multiple_string(buffer)
}

/// Decodes a simple UTF-16BE string (`atsc_a65_Decode_simple_UTF16_string`).
pub fn atsc_a65_decode_simple_utf16_string(
    handle: &mut AtscA65Handle,
    buffer: &[u8],
) -> Option<String> {
    handle.decode_simple_utf16_string(buffer)
}

/// Converts ATSC A/65 GPS seconds to a Unix epoch timestamp (`atsc_a65_GPSTimeToEpoch`).
pub const fn atsc_a65_gps_time_to_epoch(
    seconds: i64,
    gps_to_epoch_leaptime_offset: i64,
) -> i64 {
    seconds + GPS_UTC_EPOCH_OFFSET - gps_to_epoch_leaptime_offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_lang_requires_at_least_three_bytes() {
        assert_eq!(AtscA65Handle::new(None).lang(), None);
        assert_eq!(AtscA65Handle::new(Some("")).lang(), None);
        assert_eq!(AtscA65Handle::new(Some("en")).lang(), None);
        assert_eq!(AtscA65Handle::new(Some("eng")).lang(), Some("eng"));
    }

    #[test]
    fn decode_multiple_string_filters_language_and_merges_segments() {
        // Two strings:
        // 1) "fre" -> 1 segment, mode 0x00, "Oui"
        // 2) "eng" -> 2 segments: mode 0x00 "Hi ", mode 0x04 [0x1F, 0x40] ("Пр")
        let payload = [
            2u8,
            b'f', b'r', b'e', 1, ATSC_A65_COMPRESSION_NONE, 0x00, 3, b'O', b'u', b'i',
            b'e', b'n', b'g', 2,
            ATSC_A65_COMPRESSION_NONE, 0x00, 3, b'H', b'i', b' ',
            ATSC_A65_COMPRESSION_NONE, 0x04, 2, 0x1F, 0x40,
        ];

        let mut eng = atsc_a65_handle_new(Some("eng"));
        assert_eq!(
            atsc_a65_decode_multiple_string(&mut eng, &payload).as_deref(),
            Some("Hi \u{041F}\u{0440}")
        );

        let mut spa = atsc_a65_handle_new(Some("spa"));
        assert_eq!(atsc_a65_decode_multiple_string(&mut spa, &payload), None);
        atsc_a65_handle_release(eng);
        atsc_a65_handle_release(spa);
    }

    #[test]
    fn decode_multiple_string_handles_reserved_modes_compression_and_truncation() {
        let mut handle = AtscA65Handle::new(None);

        // Segment 1 uses reserved mode 0x07 (ignored), segment 2 uses mode 0x00 ("OK"),
        // segment 3 uses Huffman compression (skipped).
        let payload = [
            1u8,
            b'e', b'n', b'g', 3,
            ATSC_A65_COMPRESSION_NONE, 0x07, 2, 0x00, 0x01,
            ATSC_A65_COMPRESSION_NONE, 0x00, 2, b'O', b'K',
            ATSC_A65_COMPRESSION_HUFFMAN_C4C5, 0x00, 2, b'N', b'O',
        ];
        assert_eq!(handle.decode_multiple_string(&payload).as_deref(), Some("OK"));

        // Truncated segment payload returns None even if an earlier string succeeded.
        let truncated = [
            2u8,
            b'e', b'n', b'g', 1, ATSC_A65_COMPRESSION_NONE, 0x00, 2, b'O', b'K',
            b'f', b'r', b'e', 1, ATSC_A65_COMPRESSION_NONE, 0x00, 5, b'A', b'B',
        ];
        assert_eq!(handle.decode_multiple_string(&truncated), None);
    }

    #[test]
    fn decode_simple_utf16_string_and_gps_epoch() {
        let mut handle = AtscA65Handle::new(None);
        // "A😀\0" in UTF-16BE
        let utf16be = [0x00, 0x41, 0xD8, 0x3D, 0xDE, 0x00, 0x00, 0x00];
        assert_eq!(
            atsc_a65_decode_simple_utf16_string(&mut handle, &utf16be).as_deref(),
            Some("A😀")
        );

        // Empty, odd-length, and unpaired surrogate inputs fail.
        assert_eq!(handle.decode_simple_utf16_string(&[]), None);
        assert_eq!(handle.decode_simple_utf16_string(&[0x00, 0x41, 0x00]), None);
        assert_eq!(handle.decode_simple_utf16_string(&[0xD8, 0x00]), None);

        // GPS time conversion: GPS epoch 0 + offset - 18s leap seconds.
        assert_eq!(atsc_a65_gps_time_to_epoch(1000, 18), 315_965_782);
    }
}
