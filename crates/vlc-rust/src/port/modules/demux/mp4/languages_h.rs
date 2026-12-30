//! QuickTime language codes and ISO-639-2/T conversion.
//!
//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/languages.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Licensed under GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// ISO-639-2/T language codes for QuickTime / Macintosh language table indices `0..=94`.
pub const QT_TO_ISO639_2T_LOWER: [[u8; 3]; 95] = [
    *b"eng", *b"fra", *b"deu", *b"ita", *b"nld", // 0-4
    *b"swe", *b"spa", *b"dan", *b"por", *b"nor", // 5-9
    *b"heb", *b"jpn", *b"ara", *b"fin", *b"gre", // 10-14
    *b"isl", *b"mlt", *b"tur", *b"hrv", *b"zho", // 15-19
    *b"urd", *b"hin", *b"tha", *b"kor", *b"lit", // 20-24
    *b"pol", *b"hun", *b"est", *b"lav", *b"sme", // 25-29
    *b"fao", *b"fas", *b"rus", *b"zho", *b"nld", // 30-34 (nld==flemish)
    *b"gle", *b"sqi", *b"ron", *b"ces", *b"slk", // 35-39
    *b"slv", *b"yid", *b"srp", *b"mkd", *b"bul", // 40-44
    *b"ukr", *b"bel", *b"uzb", *b"kaz", *b"aze", // 45-49
    *b"aze", *b"hye", *b"kat", *b"mol", *b"kir", // 50-54
    *b"tgk", *b"tuk", *b"mon", *b"mon", *b"pus", // 55-59
    *b"kur", *b"kas", *b"snd", *b"bod", *b"nep", // 60-64
    *b"san", *b"mar", *b"ben", *b"asm", *b"guj", // 65-69
    *b"pan", *b"ori", *b"mal", *b"kan", *b"tam", // 70-74
    *b"tel", *b"sin", *b"mya", *b"khm", *b"lao", // 75-79
    *b"vie", *b"ind", *b"tgl", *b"msa", *b"msa", // 80-84
    *b"amh", *b"tir", *b"orm", *b"som", *b"swa", // 85-89
    *b"kin", *b"run", *b"nya", *b"mlg", *b"epo", // 90-94
];

/// ISO-639-2/T language codes for QuickTime / Macintosh language table indices `128..=148`.
pub const QT_TO_ISO639_2T_UPPER: [[u8; 3]; 21] = [
    *b"cym", *b"eus", *b"cat", *b"lat", *b"que", // 128-132
    *b"grn", *b"aym", *b"tat", *b"uig", *b"dzo", // 133-137
    *b"jaw", *b"sun", *b"glg", *b"afr", *b"bre", // 138-142
    *b"iku", *b"gla", *b"glv", *b"gle", *b"ton", // 143-147
    *b"gre",                                     // 148
];

/// Packed ISO-639-2/T code representing `"und"` (undetermined).
pub const QT_LANGUAGE_UND: u16 = 0x55C4;

/// Macintosh unspecified language code sentinel (`0x7FFF`).
pub const QT_LANGUAGE_UNSPECIFIED: u16 = 0x7FFF;

/// Result of decoding a QuickTime / MP4 16-bit language code.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DecodedQtLanguage {
    /// Three-byte ISO-639-2/T language code.
    pub iso639_2t: [u8; 3],
    /// `true` if decoded from Macintosh language tables, `false` if packed ISO-639-2/T.
    pub from_mac_tables: bool,
}

impl DecodedQtLanguage {
    /// Returns the 3-character ISO-639-2/T code as a UTF-8 string slice when valid ASCII/UTF-8.
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.iso639_2t).ok()
    }
}

/// Decodes a 16-bit QuickTime or ISO BMFF language code into a 3-byte ISO-639-2/T code.
///
/// Mirrors upstream `decodeQtLanguageCode(uint16_t i_language_code, char *psz_iso, bool *b_mactables)`.
///
/// - For codes `< 0x400` or `== 0x7FFF`, sets `*b_mactables = true` and looks up the
///   Macintosh language tables (`0..=94` and `128..=148`), returning `false` if unmapped.
/// - Otherwise, sets `*b_mactables = false`, zeroes `psz_iso` and returns `false` for
///   `0x55C4` (`"und"`), or unpacks the three 5-bit lowercase ASCII offsets (`+ 0x60`).
pub fn decode_qt_language_code(
    i_language_code: u16,
    psz_iso: &mut [u8; 3],
    b_mactables: &mut bool,
) -> bool {
    if i_language_code < 0x400 || i_language_code == QT_LANGUAGE_UNSPECIFIED {
        *b_mactables = true;
        if let Some(code) = QT_TO_ISO639_2T_LOWER.get(i_language_code as usize) {
            *psz_iso = *code;
            true
        } else if (128..=148).contains(&i_language_code) {
            *psz_iso = QT_TO_ISO639_2T_UPPER[(i_language_code - 128) as usize];
            true
        } else {
            false
        }
    } else {
        *b_mactables = false;
        // Packed ISO-639-2/T: (('f' - 0x60) << 10) | (('r' - 0x60) << 5) | ('a' - 0x60)
        if i_language_code == QT_LANGUAGE_UND {
            *psz_iso = [0, 0, 0];
            return false;
        }

        for (i, slot) in psz_iso.iter_mut().enumerate() {
            *slot = (((i_language_code >> ((2 - i) * 5)) & 0x1f) as u8) + 0x60;
        }
        true
    }
}

/// Convenience wrapper around [`decode_qt_language_code`] returning `Some(DecodedQtLanguage)`
/// on success or `None` when the language code is unmapped or `"und"`.
pub fn decode_qt_language(language_code: u16) -> Option<DecodedQtLanguage> {
    let mut iso639_2t = [0u8; 3];
    let mut from_mac_tables = false;
    if decode_qt_language_code(language_code, &mut iso639_2t, &mut from_mac_tables) {
        Some(DecodedQtLanguage {
            iso639_2t,
            from_mac_tables,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_mac_lower_and_upper_tables() {
        let mut iso = [0u8; 3];
        let mut mactables = false;

        assert!(decode_qt_language_code(0, &mut iso, &mut mactables));
        assert!(mactables);
        assert_eq!(&iso, b"eng");

        assert!(decode_qt_language_code(94, &mut iso, &mut mactables));
        assert!(mactables);
        assert_eq!(&iso, b"epo");

        assert!(decode_qt_language_code(128, &mut iso, &mut mactables));
        assert!(mactables);
        assert_eq!(&iso, b"cym");

        assert!(decode_qt_language_code(148, &mut iso, &mut mactables));
        assert!(mactables);
        assert_eq!(&iso, b"gre");
    }

    #[test]
    fn rejects_unmapped_and_unspecified_mac_codes() {
        for code in [95u16, 127, 149, 0x3FF, QT_LANGUAGE_UNSPECIFIED] {
            let mut iso = *b"xyz";
            let mut mactables = false;
            assert!(!decode_qt_language_code(code, &mut iso, &mut mactables));
            assert!(mactables);
            assert_eq!(&iso, b"xyz");
        }
    }

    #[test]
    fn decodes_packed_iso639_2t_and_handles_und() {
        // "fra": (('f' - 0x60) << 10) | (('r' - 0x60) << 5) | ('a' - 0x60)
        let fra_code: u16 = ((b'f' - 0x60) as u16) << 10
            | ((b'r' - 0x60) as u16) << 5
            | ((b'a' - 0x60) as u16);
        let decoded = decode_qt_language(fra_code).expect("fra should decode");
        assert!(!decoded.from_mac_tables);
        assert_eq!(decoded.as_str(), Some("fra"));

        let mut iso = *b"abc";
        let mut mactables = true;
        assert!(!decode_qt_language_code(
            QT_LANGUAGE_UND,
            &mut iso,
            &mut mactables
        ));
        assert!(!mactables);
        assert_eq!(iso, [0, 0, 0]);
        assert_eq!(decode_qt_language(QT_LANGUAGE_UND), None);
    }
}
