//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/ID3Meta.h`
//! (and its inline text-decoding helpers from `modules/meta_engine/ID3Text.h`).
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// ID3v2 frame text encoding byte (`ID3_ENCODING_*` in `ID3Text.h`).
pub const ID3_ENCODING_ISO_8859_1: u8 = 0x00;
/// UTF-16 with BOM.
pub const ID3_ENCODING_UTF16: u8 = 0x01;
/// UTF-16BE without BOM (ID3v2.4).
pub const ID3_ENCODING_UTF16BE: u8 = 0x02;
/// UTF-8 (ID3v2.4).
pub const ID3_ENCODING_UTF8: u8 = 0x03;

/// `WXXX` user-defined URL link frame FourCC.
pub const FOURCC_WXXX: VlcFourcc = VlcFourcc::from_bytes(*b"WXXX");
/// `TXXX` user-defined text information frame FourCC.
pub const FOURCC_TXXX: VlcFourcc = VlcFourcc::from_bytes(*b"TXXX");

/// Standard VLC metadata key types (`vlc_meta_type_t` in `include/vlc_meta.h`).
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
    EsNowPlaying,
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
    Compilation,
}

impl VlcMetaType {
    /// Canonical key string matching `vlc_meta_TypeToString` in `src/input/meta.c`.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Genre => "Genre",
            Self::Copyright => "Copyright",
            Self::Album => "Album",
            Self::TrackNumber => "Track number",
            Self::Description => "Description",
            Self::Rating => "Rating",
            Self::Date => "Date",
            Self::Setting => "Setting",
            Self::Url => "URL",
            Self::Language => "Language",
            Self::NowPlaying | Self::EsNowPlaying => "Now Playing",
            Self::Publisher => "Publisher",
            Self::EncodedBy => "Encoded by",
            Self::ArtworkUrl => "Artwork URL",
            Self::TrackId => "Track ID",
            Self::TrackTotal => "Number of Tracks",
            Self::Director => "Director",
            Self::Season => "Season",
            Self::Episode => "Episode",
            Self::ShowName => "Show Name",
            Self::Actors => "Actors",
            Self::AlbumArtist => "Album Artist",
            Self::DiscNumber => "Disc number",
            Self::DiscTotal => "Total disc number",
            Self::Compilation => "Compilation",
        }
    }

    /// Returns `true` if `key` matches one of the standard `vlc_meta_type_t` keys.
    pub fn is_standard_key(key: &str) -> bool {
        matches!(
            key,
            "Title"
                | "Artist"
                | "Genre"
                | "Copyright"
                | "Album"
                | "Track number"
                | "Description"
                | "Rating"
                | "Date"
                | "Setting"
                | "URL"
                | "Language"
                | "Now Playing"
                | "Publisher"
                | "Encoded by"
                | "Artwork URL"
                | "Track ID"
                | "Number of Tracks"
                | "Director"
                | "Season"
                | "Episode"
                | "Show Name"
                | "Actors"
                | "Album Artist"
                | "Disc number"
                | "Total disc number"
                | "Compilation"
        )
    }
}

/// Mapping from an ID3v2 text frame FourCC to a VLC metadata type or extra field.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Id3TagMapping {
    pub tag: VlcFourcc,
    pub meta_type: VlcMetaType,
    pub extra_key: Option<&'static str>,
}

/// Static lookup table matching `ID3_tag_to_metatype` in `ID3Meta.h`.
pub const ID3_TAG_TO_METATYPE: &[Id3TagMapping] = &[
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TALB"),
        meta_type: VlcMetaType::Album,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TCMP"),
        meta_type: VlcMetaType::Compilation,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TDRC"),
        meta_type: VlcMetaType::Date,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TENC"),
        meta_type: VlcMetaType::Title,
        extra_key: Some("Encoder"),
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TIT2"),
        meta_type: VlcMetaType::Title,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TOPE"),
        meta_type: VlcMetaType::Title,
        extra_key: Some("Original Artist"),
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TORY"),
        meta_type: VlcMetaType::Title,
        extra_key: Some("Original Release Year"),
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TPE1"),
        meta_type: VlcMetaType::Artist,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TPE2"),
        meta_type: VlcMetaType::AlbumArtist,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TRSN"),
        meta_type: VlcMetaType::Publisher,
        extra_key: None,
    },
    Id3TagMapping {
        tag: VlcFourcc::from_bytes(*b"TRSO"),
        meta_type: VlcMetaType::Title,
        extra_key: Some("Radio Station Owner"),
    },
];

/// Size in bytes of the NUL terminator for the given ID3v2 text encoding
/// (`ID3TextTerminatorSize` in `ID3Text.h`).
pub const fn id3_text_terminator_size(charset: u8) -> usize {
    if charset == ID3_ENCODING_UTF16 || charset == ID3_ENCODING_UTF16BE {
        2
    } else {
        1
    }
}

/// Length in bytes of the first NUL-terminated string in `buf`, terminator
/// excluded, or `None` if not terminated (`ID3TextLength` in `ID3Text.h`).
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

fn decode_utf16_units(bytes: &[u8], little_endian: bool) -> Option<String> {
    let mut out = String::new();
    let iter = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .take_while(|&unit| unit != 0);

    for decoded in char::decode_utf16(iter) {
        match decoded {
            Ok(ch) => out.push(ch),
            Err(_) => return None,
        }
    }
    Some(out)
}

/// Decodes an ID3 text payload given an explicit `charset` (`ID3TextConv`).
///
/// Stops at the first NUL terminator so caller semantics match C strings.
pub fn id3_text_conv(buf: &[u8], charset: u8) -> Option<String> {
    if buf.is_empty() || charset > ID3_ENCODING_UTF8 {
        return None;
    }

    match charset {
        ID3_ENCODING_ISO_8859_1 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            let mut s = String::with_capacity(end);
            for &b in &buf[..end] {
                s.push(char::from(b));
            }
            Some(s)
        }
        ID3_ENCODING_UTF16 => {
            if buf.len() < 2 {
                return Some(String::new());
            }
            match (buf[0], buf[1]) {
                (0xFF, 0xFE) => decode_utf16_units(&buf[2..], true),
                (0xFE, 0xFF) => decode_utf16_units(&buf[2..], false),
                _ => decode_utf16_units(buf, false),
            }
        }
        ID3_ENCODING_UTF16BE => decode_utf16_units(buf, false),
        ID3_ENCODING_UTF8 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            std::str::from_utf8(&buf[..end]).ok().map(str::to_owned)
        }
        _ => None,
    }
}

/// Decodes an ID3 text frame whose first byte is the encoding selector
/// (`ID3TextConvert`).
pub fn id3_text_convert(buf: &[u8]) -> Option<String> {
    let (&encoding, payload) = buf.split_first()?;
    id3_text_conv(payload, encoding)
}

/// Counts extra (non-standard) metadata entries stored in `meta`.
pub fn meta_extra_count(meta: &VlcMeta) -> usize {
    meta.fields
        .keys()
        .filter(|k| !VlcMetaType::is_standard_key(k))
        .count()
}

/// Handles a standard or extra text tag frame (`ID3TextTagHandler`).
pub fn id3_text_tag_handler(
    buf: &[u8],
    meta_type: VlcMetaType,
    extra_key: Option<&str>,
    meta: &mut VlcMeta,
    updated: Option<&mut bool>,
) -> bool {
    let converted = id3_text_convert(buf);
    if let Some(ref text) = converted {
        if !text.is_empty() {
            let key = extra_key.unwrap_or_else(|| meta_type.as_key());
            let old = meta.get(key);
            if old != Some(text.as_str()) {
                if let Some(flag) = updated {
                    *flag = true;
                }
                meta.set(key, text.as_str());
            }
        }
    }
    converted.is_some()
}

/// Handles an ID3v2 `WXXX` link frame (`ID3LinkFrameTagHandler`).
pub fn id3_link_frame_tag_handler(
    buf: &[u8],
    meta: &mut VlcMeta,
    updated: Option<&mut bool>,
) -> bool {
    if buf.len() <= 13 {
        return false;
    }

    let desc_and_url = &buf[1..];
    let len = desc_and_url.len();
    let desclen = desc_and_url.iter().position(|&b| b == 0).unwrap_or(len);

    if desclen < len - 1 && desclen > 11 && desc_and_url.starts_with(b"artworkURL_") {
        let raw_url = &desc_and_url[desclen + 1..];
        let url_end = raw_url.iter().position(|&b| b == 0).unwrap_or(raw_url.len());
        let url = String::from_utf8_lossy(&raw_url[..url_end]).into_owned();
        let artwork_key = VlcMetaType::ArtworkUrl.as_key();
        let changed = meta.get(artwork_key) != Some(url.as_str());
        if changed {
            meta.set(artwork_key, url);
            if let Some(flag) = updated {
                *flag = true;
            }
        }
    }

    true
}

/// Dispatches an ID3v2 tag frame payload into `meta` (`ID3HandleTag`).
///
/// Returns `true` if the frame was recognized and handled according to
/// upstream `ID3Meta.h` semantics.
pub fn id3_handle_tag(
    buf: &[u8],
    tag: VlcFourcc,
    meta: &mut VlcMeta,
    updated: Option<&mut bool>,
) -> bool {
    if tag == FOURCC_WXXX {
        return id3_link_frame_tag_handler(buf, meta, updated);
    }

    if tag == FOURCC_TXXX {
        let Some(key) = id3_text_convert(buf) else {
            return false;
        };
        let encoding = buf[0];
        let val_offset = match id3_text_length(&buf[1..], encoding) {
            None => buf.len(),
            Some(key_len) => 1 + key_len + id3_text_terminator_size(encoding),
        };
        if val_offset < buf.len()
            && key.len() >= 11
            && key.as_bytes()[..11].eq_ignore_ascii_case(b"REPLAYGAIN_")
        {
            if let Some(val) = id3_text_conv(&buf[val_offset..], encoding) {
                meta.set(key, val);
            }
        }
        return meta_extra_count(meta) > 0;
    }

    if tag.to_bytes()[0] == b'T' {
        for mapping in ID3_TAG_TO_METATYPE {
            if mapping.tag == tag {
                return id3_text_tag_handler(
                    buf,
                    mapping.meta_type,
                    mapping.extra_key,
                    meta,
                    updated,
                );
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_tags_standard_and_extra_and_updated_flag() {
        let mut meta = VlcMeta::new();
        let mut updated = false;

        // TIT2 with ISO-8859-1 encoding (0x00)
        let title_payload = b"\x00Midnight Express";
        assert!(id3_handle_tag(
            title_payload,
            VlcFourcc::from_bytes(*b"TIT2"),
            &mut meta,
            Some(&mut updated)
        ));
        assert!(updated);
        assert_eq!(meta.get("Title"), Some("Midnight Express"));

        // Re-applying identical value must not set `updated`
        updated = false;
        assert!(id3_handle_tag(
            title_payload,
            VlcFourcc::from_bytes(*b"TIT2"),
            &mut meta,
            Some(&mut updated)
        ));
        assert!(!updated);

        // TENC maps to extra key "Encoder"
        let enc_payload = b"\x03Lavf60.16.100\x00";
        assert!(id3_handle_tag(
            enc_payload,
            VlcFourcc::from_bytes(*b"TENC"),
            &mut meta,
            Some(&mut updated)
        ));
        assert!(updated);
        assert_eq!(meta.get("Encoder"), Some("Lavf60.16.100"));
    }

    #[test]
    fn utf16_bom_and_utf16be_decoding() {
        let mut meta = VlcMeta::new();
        let mut updated = false;

        // TPE1 UTF-16 LE with BOM: "VLC"
        let tpe1_le = [0x01, 0xFF, 0xFE, b'V', 0x00, b'L', 0x00, b'C', 0x00, 0x00, 0x00];
        assert!(id3_handle_tag(
            &tpe1_le,
            VlcFourcc::from_bytes(*b"TPE1"),
            &mut meta,
            Some(&mut updated)
        ));
        assert!(updated);
        assert_eq!(meta.get("Artist"), Some("VLC"));

        // TALB UTF-16 BE without BOM (0x02): "OST"
        let talb_be = [0x02, 0x00, b'O', 0x00, b'S', 0x00, b'T'];
        assert!(id3_handle_tag(
            &talb_be,
            VlcFourcc::from_bytes(*b"TALB"),
            &mut meta,
            None
        ));
        assert_eq!(meta.get("Album"), Some("OST"));
    }

    #[test]
    fn txxx_replaygain_utf8_and_utf16_and_non_replaygain() {
        let mut meta = VlcMeta::new();

        // Non-REPLAYGAIN_ TXXX key should not be added as extra
        let ignored = b"\x03COMMENT\x00ignored value";
        assert!(!id3_handle_tag(ignored, FOURCC_TXXX, &mut meta, None));
        assert_eq!(meta.get("COMMENT"), None);

        // Case-insensitive REPLAYGAIN_ with UTF-8
        let rg_utf8 = b"\x03replaygain_track_gain\x00-6.50 dB";
        assert!(id3_handle_tag(rg_utf8, FOURCC_TXXX, &mut meta, None));
        assert_eq!(meta.get("replaygain_track_gain"), Some("-6.50 dB"));

        // REPLAYGAIN_ALBUM_PEAK with UTF-16 BOM + 2-byte NUL terminator
        let mut rg_utf16 = vec![ID3_ENCODING_UTF16, 0xFF, 0xFE];
        for ch in "REPLAYGAIN_ALBUM_PEAK".encode_utf16() {
            rg_utf16.extend_from_slice(&ch.to_le_bytes());
        }
        rg_utf16.extend_from_slice(&[0x00, 0x00]);
        rg_utf16.extend_from_slice(&[0xFF, 0xFE]);
        for ch in "0.98812".encode_utf16() {
            rg_utf16.extend_from_slice(&ch.to_le_bytes());
        }
        assert!(id3_handle_tag(&rg_utf16, FOURCC_TXXX, &mut meta, None));
        assert_eq!(meta.get("REPLAYGAIN_ALBUM_PEAK"), Some("0.98812"));
    }

    #[test]
    fn wxxx_artwork_url_and_edge_cases() {
        let mut meta = VlcMeta::new();
        let mut updated = false;

        // Too short (<= 13 bytes) returns false
        assert!(!id3_handle_tag(b"\x00artworkURL_", FOURCC_WXXX, &mut meta, Some(&mut updated)));
        assert!(!updated);

        // Valid artworkURL_x\0<url>
        let wxxx = b"\x00artworkURL_cover\x00https://example.org/cover.jpg";
        assert!(id3_handle_tag(wxxx, FOURCC_WXXX, &mut meta, Some(&mut updated)));
        assert!(updated);
        assert_eq!(meta.get("Artwork URL"), Some("https://example.org/cover.jpg"));

        // Unrelated WXXX description > 13 bytes still returns true but leaves Artwork URL intact
        updated = false;
        let other_wxxx = b"\x00homepage_link\x00https://example.org";
        assert!(id3_handle_tag(other_wxxx, FOURCC_WXXX, &mut meta, Some(&mut updated)));
        assert!(!updated);
        assert_eq!(meta.get("Artwork URL"), Some("https://example.org/cover.jpg"));

        // Unknown tag and empty/invalid encoding
        assert!(!id3_handle_tag(
            b"\x00data",
            VlcFourcc::from_bytes(*b"APIC"),
            &mut meta,
            None
        ));
        assert!(!id3_handle_tag(
            b"\x99bad",
            VlcFourcc::from_bytes(*b"TIT2"),
            &mut meta,
            None
        ));
        assert!(!id3_handle_tag(
            b"",
            VlcFourcc::from_bytes(*b"TIT2"),
            &mut meta,
            None
        ));
    }
}
