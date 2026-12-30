//! Pure-Rust port of `videolan/vlc` `modules/codec/atsc_a65.h` (ATSC A/65 decoding helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/codec/atsc_a65.h` (Copyright (C) 2016 - VideoLAN Authors)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Seconds between the Unix epoch (1970-01-01T00:00:00Z) and the GPS epoch (1980-01-06T00:00:00Z).
pub const GPS_UTC_EPOCH_OFFSET: i64 = 315_964_800;

/// ATSC A/65 multiple-string compression types.
pub const ATSC_A65_COMPRESSION_NONE: u8 = 0x00;
pub const ATSC_A65_COMPRESSION_HUFFMAN_C4C5: u8 = 0x01;
pub const ATSC_A65_COMPRESSION_HUFFMAN_C6C7: u8 = 0x02;

/// ATSC A/65 multiple-string encoding modes.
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

const ATSC_A65_MODE_RESERVED_RANGES: [(u8, u8); 6] = [
    (0x07, 0x08),
    (0x11, 0x1F),
    (0x28, 0x2F),
    (0x34, 0x3D),
    (0x42, 0x47),
    (0x49, 0xDF),
];

/// Stateful decoding context corresponding to `struct atsc_a65_handle_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AtscA65Handle {
    lang: Option<String>,
}

/// C-compatible alias for [`AtscA65Handle`].
#[allow(non_camel_case_types)]
pub type atsc_a65_handle_t = AtscA65Handle;

impl AtscA65Handle {
    /// Creates a new ATSC A/65 decoding handle.
    ///
    /// Matches `atsc_a65_handle_New`: a language filter is stored only when `lang`
    /// has more than 2 bytes (i.e. a 3-letter ISO 639-2 code).
    pub fn new(lang: Option<&str>) -> Self {
        let filtered_lang = match lang {
            Some(s) if s.len() > 2 => Some(s.to_owned()),
            _ => None,
        };
        Self {
            lang: filtered_lang,
        }
    }

    /// Returns the configured ISO 639-2 language filter, if any.
    pub fn lang(&self) -> Option<&str> {
        self.lang.as_deref()
    }

    /// Decodes an ATSC A/65 Multiple String Structure (`multiple_string_structure()`).
    ///
    /// Returns `None` if `buffer` is empty, malformed/truncated, or produces no
    /// decoded segments matching the configured language filter.
    pub fn decode_multiple_string(&self, buffer: &[u8]) -> Option<String> {
        let (&nb_strings, mut rest) = buffer.split_first()?;
        let mut result: Option<String> = None;

        for _ in 0..nb_strings {
            if rest.len() < 4 {
                return None;
            }
            let (lang_bytes, after_lang) = rest.split_at(3);
            let nb_segments = after_lang[0];
            rest = &after_lang[1..];

            let mut skip = match &self.lang {
                Some(filter) => filter.as_bytes().get(..3) != Some(lang_bytes),
                None => false,
            };

            for _ in 0..nb_segments {
                if rest.len() < 3 {
                    return None;
                }
                let compression = rest[0];
                let mode = rest[1];
                let byte_count = rest[2] as usize;
                rest = &rest[3..];

                if rest.len() < byte_count {
                    return None;
                }
                let (segment_bytes, after_segment) = rest.split_at(byte_count);
                rest = after_segment;

                if compression != ATSC_A65_COMPRESSION_NONE {
                    skip = true;
                }

                if !skip {
                    let _ = decode_encoding_set(segment_bytes, &mut result, mode);
                }
            }
        }

        result
    }

    /// Decodes a raw big-endian UTF-16 byte buffer into UTF-8.
    ///
    /// Returns `None` if `buffer` is empty, has an odd byte length, or contains
    /// unpaired UTF-16 surrogates.
    pub fn decode_simple_utf16_string(&self, buffer: &[u8]) -> Option<String> {
        if buffer.is_empty() || buffer.len() % 2 != 0 {
            return None;
        }

        let units = buffer
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));

        let mut out = String::with_capacity(buffer.len());
        for ch in char::decode_utf16(units) {
            match ch {
                Ok(c) => out.push(c),
                Err(_) => return None,
            }
        }

        if out.ends_with('\0') {
            out.pop();
        }

        Some(out)
    }
}

fn is_reserved_mode(mode: u8) -> bool {
    ATSC_A65_MODE_RESERVED_RANGES
        .iter()
        .any(|&(start, end)| mode >= start && mode <= end)
}

fn decode_encoding_set(src: &[u8], out: &mut Option<String>, mode: u8) -> bool {
    if src.is_empty() || is_reserved_mode(mode) || mode > ATSC_A65_MODE_UNICODE_RANGE_END {
        return false;
    }

    let units = src.iter().map(|&b| u16::from_be_bytes([mode, b]));
    let mut decoded = String::with_capacity(src.len() * 2);
    for ch in char::decode_utf16(units) {
        match ch {
            Ok(c) => decoded.push(c),
            Err(_) => return false,
        }
    }

    let buf = out.get_or_insert_with(String::new);
    buf.push_str(&decoded);
    true
}

/// Allocates a new ATSC A/65 decoding handle (`atsc_a65_handle_New`).
pub fn atsc_a65_handle_new(lang: Option<&str>) -> AtscA65Handle {
    AtscA65Handle::new(lang)
}

/// Releases an ATSC A/65 decoding handle (`atsc_a65_handle_Release`).
pub fn atsc_a65_handle_release(_handle: AtscA65Handle) {}

/// Decodes an ATSC A/65 Multiple String Structure (`atsc_a65_Decode_multiple_string`).
pub fn atsc_a65_decode_multiple_string(handle: &AtscA65Handle, buffer: &[u8]) -> Option<String> {
    handle.decode_multiple_string(buffer)
}

/// Decodes a simple UTF-16BE string (`atsc_a65_Decode_simple_UTF16_string`).
pub fn atsc_a65_decode_simple_utf16_string(
    handle: &AtscA65Handle,
    buffer: &[u8],
) -> Option<String> {
    handle.decode_simple_utf16_string(buffer)
}

/// Converts ATSC GPS seconds (since 1980-01-06T00:00:00Z) to Unix epoch seconds
/// (`atsc_a65_GPSTimeToEpoch`).
#[inline]
pub const fn atsc_a65_gps_time_to_epoch(
    seconds: i64,
    gps_to_epoch_leaptime_offset: i64,
) -> i64 {
    seconds
        .saturating_add(GPS_UTC_EPOCH_OFFSET)
        .saturating_sub(gps_to_epoch_leaptime_offset)
}

/// Converts ATSC GPS seconds to a microsecond [`VlcTick`] timestamp.
#[inline]
pub const fn atsc_a65_gps_time_to_tick(
    seconds: i64,
    gps_to_epoch_leaptime_offset: i64,
) -> VlcTick {
    vlc_tick_from_sec(atsc_a65_gps_time_to_epoch(
        seconds,
        gps_to_epoch_leaptime_offset,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gps_time_to_epoch_and_tick() {
        assert_eq!(GPS_UTC_EPOCH_OFFSET, 315_964_800);
        // Example: 1_400_000_000 GPS seconds with 18 leap seconds.
        let epoch = atsc_a65_gps_time_to_epoch(1_400_000_000, 18);
        assert_eq!(epoch, 1_400_000_000 + 315_964_800 - 18);
        assert_eq!(
            atsc_a65_gps_time_to_tick(1_400_000_000, 18),
            epoch * CLOCK_FREQ
        );
    }

    #[test]
    fn handle_language_filter_and_multiple_string_decoding() {
        // Languages <= 2 chars are ignored just like strnlen(psz_lang, 3) > 2 in C.
        let unfiltered = atsc_a65_handle_new(Some("en"));
        assert_eq!(unfiltered.lang(), None);

        let eng_handle = atsc_a65_handle_new(Some("eng"));
        assert_eq!(eng_handle.lang(), Some("eng"));

        // 2 strings: "fre" ("Bonjour") and "eng" (2 segments: "Hi " in mode 0x00, "Ω" in mode 0x03).
        let mss: Vec<u8> = vec![
            0x02, // nb_strings = 2
            b'f', b'r', b'e', 0x01, // "fre", 1 segment
            0x00, 0x00, 0x07, b'B', b'o', b'n', b'j', b'o', b'u', b'r',
            b'e', b'n', b'g', 0x02, // "eng", 2 segments
            0x00, 0x00, 0x03, b'H', b'i', b' ',
            0x00, 0x03, 0x01, 0xA9, // U+03A9 = 'Ω'
        ];

        assert_eq!(
            atsc_a65_decode_multiple_string(&eng_handle, &mss),
            Some("Hi Ω".to_string())
        );
        assert_eq!(
            atsc_a65_decode_multiple_string(&unfiltered, &mss),
            Some("BonjourHi Ω".to_string())
        );
        atsc_a65_handle_release(eng_handle);
        atsc_a65_handle_release(unfiltered);
    }

    #[test]
    fn multiple_string_skips_compressed_and_reserved_and_rejects_truncated() {
        let handle = AtscA65Handle::new(None);

        // Compressed segment (0x01) followed by reserved mode (0x07) -> yields None.
        let skipped = [
            0x02,
            b'e', b'n', b'g', 0x01,
            ATSC_A65_COMPRESSION_HUFFMAN_C4C5, 0x00, 0x02, b'a', b'b',
            b'e', b'n', b'g', 0x01,
            ATSC_A65_COMPRESSION_NONE, 0x07, 0x01, 0x41,
        ];
        assert_eq!(handle.decode_multiple_string(&skipped), None);

        // Empty or truncated input returns None.
        assert_eq!(handle.decode_multiple_string(&[]), None);
        let truncated = [0x01, b'e', b'n', b'g', 0x01, 0x00, 0x00, 0x05, b'A', b'B'];
        assert_eq!(handle.decode_multiple_string(&truncated), None);
    }

    #[test]
    fn simple_utf16_decoding_and_validation() {
        let handle = AtscA65Handle::new(None);

        // "ATSC" + U+1F600 (surrogate pair D83D DE00) + trailing NUL in UTF-16BE.
        let utf16be = [
            0x00, b'A', 0x00, b'T', 0x00, b'S', 0x00, b'C',
            0xD8, 0x3D, 0xDE, 0x00,
            0x00, 0x00,
        ];
        assert_eq!(
            atsc_a65_decode_simple_utf16_string(&handle, &utf16be),
            Some("ATSC😀".to_string())
        );

        // Empty, odd-length, or invalid surrogate returns None.
        assert_eq!(handle.decode_simple_utf16_string(&[]), None);
        assert_eq!(handle.decode_simple_utf16_string(&[0x00, b'A', 0x00]), None);
        assert_eq!(handle.decode_simple_utf16_string(&[0xD8, 0x00]), None);
    }
}
