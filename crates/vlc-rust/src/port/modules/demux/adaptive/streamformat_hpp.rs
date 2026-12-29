//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/StreamFormat.hpp`.
//!
//! Preserves upstream `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later provenance
//! (`Copyright (C) 2015 - VideoLAN and VLC authors`).

use std::fmt;

use crate::prelude::*;

/// Supported adaptive stream container and elementary packet formats.
///
/// Mirrors `adaptive::StreamFormat::Type` from
/// `modules/demux/adaptive/StreamFormat.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
    #[default]
    Unsupported,
    MPEG2TS,
    MP4,
    WebM,
    Ogg,
    WebVTT,
    TTML,
    PackedAAC,
    PackedMP3,
    PackedAC3,
    Unknown,
}

/// Alias matching the nested C++ `StreamFormat::Type` enum name.
pub type Type = StreamFormatType;

impl StreamFormatType {
    /// Returns the human-readable format label matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MPEG2TS => "TS",
            Self::MP4 => "MP4",
            Self::WebVTT => "WebVTT",
            Self::TTML => "Timed Text",
            Self::PackedAAC => "Packed AAC",
            Self::PackedMP3 => "Packed MP3",
            Self::PackedAC3 => "Packed AC-3",
            Self::WebM => "WebM",
            Self::Ogg => "Ogg",
            Self::Unsupported => "Unsupported",
            Self::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormatType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Adaptive stream format classifier supporting construction from an explicit
/// [`StreamFormatType`], a MIME content-type string, or initial peeked stream bytes.
///
/// Mirrors `class adaptive::StreamFormat` from
/// `modules/demux/adaptive/StreamFormat.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    format_type: StreamFormatType,
}

impl StreamFormat {
    /// Number of initial bytes requested when probing a stream format.
    ///
    /// Mirrors `StreamFormat::PEEK_SIZE`.
    pub const PEEK_SIZE: usize = 4096;

    /// Constructs a [`StreamFormat`] with the given [`StreamFormatType`].
    ///
    /// Mirrors `StreamFormat::StreamFormat(Type)`.
    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    /// Constructs an unsupported [`StreamFormat`], matching the default
    /// `StreamFormat(Type = Type::Unsupported)` constructor.
    pub const fn unsupported() -> Self {
        Self {
            format_type: StreamFormatType::Unsupported,
        }
    }

    /// Constructs a [`StreamFormat`] by inspecting an HTTP/manifest MIME type.
    ///
    /// Mirrors `explicit StreamFormat::StreamFormat(const std::string &mime)`.
    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        let format_type = match lower.find('/') {
            Some(pos) => match &lower[pos + 1..] {
                "mp4" => StreamFormatType::MP4,
                "aac" => StreamFormatType::PackedAAC,
                "mpeg" | "mp3" => StreamFormatType::PackedMP3,
                "ac3" => StreamFormatType::PackedAC3,
                "mp2t" => StreamFormatType::MPEG2TS,
                "vtt" => StreamFormatType::WebVTT,
                "ttml+xml" => StreamFormatType::TTML,
                "webm" => StreamFormatType::WebM,
                _ => StreamFormatType::Unknown,
            },
            None => StreamFormatType::Unknown,
        };
        Self { format_type }
    }

    /// Constructs a [`StreamFormat`] by probing the leading bytes of a media segment.
    ///
    /// Skips leading PNG wrappers (if present) and ID3v2 tags, then checks
    /// container and elementary audio/subtitle signatures.
    ///
    /// Mirrors `StreamFormat::StreamFormat(const void *, size_t)`.
    pub fn from_bytes(mut data: &[u8]) -> Self {
        // Skip PNG junk if present.
        if data.len() >= 20 && data.starts_with(b"\x89PNG\r\n\x1A\n") {
            data = &data[8..];
            while data.len() >= 12 {
                let chunk = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let cktype = VlcFourcc::from_bytes([data[4], data[5], data[6], data[7]]);
                if chunk > data.len() - 12 {
                    break;
                }
                data = &data[chunk + 12..];
                if cktype == VlcFourcc::from_bytes(*b"IEND") {
                    break;
                }
            }
        }

        // Skip leading ID3v2 tags if any.
        while id3_is_tag(data, false) {
            let tagsize = id3_tag_size(data);
            if tagsize >= data.len() || tagsize == 0 {
                return Self::new(StreamFormatType::Unknown);
            }
            data = &data[tagsize..];
        }

        let format_type = if data.len() > 188 && data[0] == 0x47 && data[188] == 0x47 {
            StreamFormatType::MPEG2TS
        } else if data.len() > 8
            && matches!(&data[4..8], b"ftyp" | b"moov" | b"moof" | b"emsg")
        {
            StreamFormatType::MP4
        } else if is_webvtt(data) {
            StreamFormatType::WebVTT
        } else if data.len() > 4 && data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
            StreamFormatType::WebM
        } else if data.len() > 4 && data.starts_with(b"OggS") {
            StreamFormatType::Ogg
        } else if data.len() > 3
            && (data.starts_with(&[0xFF, 0xF1]) || data.starts_with(&[0xFF, 0xF9]))
        {
            StreamFormatType::PackedAAC
        } else if data.len() > 4 && data[0] == 0xFF && (data[1] & 0xE6) > 0xE0 {
            StreamFormatType::PackedMP3
        } else if data.len() > 4 && data[0] == 0x0B && data[1] == 0x77 {
            StreamFormatType::PackedAC3
        } else {
            StreamFormatType::Unknown
        };

        Self { format_type }
    }

    /// Returns the underlying [`StreamFormatType`].
    ///
    /// Mirrors `StreamFormat::operator Type() const`.
    #[inline]
    pub const fn as_type(self) -> StreamFormatType {
        self.format_type
    }

    /// Returns the human-readable format name as a static string slice.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        self.format_type.as_str()
    }

    /// Returns the human-readable format name as an owned `String`.
    ///
    /// Mirrors `std::string StreamFormat::str() const`.
    pub fn str(&self) -> String {
        self.format_type.as_str().to_owned()
    }
}

impl From<StreamFormatType> for StreamFormat {
    #[inline]
    fn from(format_type: StreamFormatType) -> Self {
        Self::new(format_type)
    }
}

impl From<StreamFormat> for StreamFormatType {
    #[inline]
    fn from(format: StreamFormat) -> Self {
        format.format_type
    }
}

impl PartialEq<StreamFormatType> for StreamFormat {
    #[inline]
    fn eq(&self, other: &StreamFormatType) -> bool {
        self.format_type == *other
    }
}

impl PartialEq<StreamFormat> for StreamFormatType {
    #[inline]
    fn eq(&self, other: &StreamFormat) -> bool {
        *self == other.format_type
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Checks whether `data` starts with a WebVTT signature (with optional UTF-8 BOM).
fn is_webvtt(data: &[u8]) -> bool {
    const WEBVTT: [u8; 9] = [0xEF, 0xBB, 0xBF, b'W', b'E', b'B', b'V', b'T', b'T'];
    for i in [3usize, 0usize] {
        let sig_len = 9 - i;
        if data.len() > 10 - i
            && data[..sig_len] == WEBVTT[i..]
            && matches!(data[sig_len], b'\n' | b'\r' | b' ' | b'\t')
        {
            return true;
        }
    }
    false
}

/// Reads a 28-bit ID3v2 syncsafe integer from a 4-byte slice.
#[inline]
fn read_syncsafe_u32(buf: &[u8]) -> usize {
    ((buf[3] as usize) & 0x7F)
        | (((buf[2] as usize) & 0x7F) << 7)
        | (((buf[1] as usize) & 0x7F) << 14)
        | (((buf[0] as usize) & 0x7F) << 21)
}

/// Mirrors `ID3TAG_IsTag(buf, len, footer)` from `modules/meta_engine/ID3Tag.h`.
fn id3_is_tag(buf: &[u8], footer: bool) -> bool {
    let magic = if footer { b"3DI" } else { b"ID3" };
    if buf.len() < 10 || &buf[..3] != magic {
        return false;
    }
    if buf[3] >= 0xFF || buf[4] >= 0xFF {
        return false;
    }
    let raw_size = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]);
    (raw_size & 0x8080_8080) == 0
}

/// Computes the total byte length of an ID3v2 tag (header + payload + optional footer),
/// returning `0` if the tag is malformed or truncated within `buf`.
fn id3_tag_size(buf: &[u8]) -> usize {
    if !id3_is_tag(buf, false) {
        return 0;
    }
    let id3_size = read_syncsafe_u32(&buf[6..10]);
    if id3_size > buf.len() - 10 {
        return 0;
    }
    let mut total_size = id3_size + 10;
    if buf.len() > total_size && id3_is_tag(&buf[total_size..], true) {
        total_size += 10;
    }

    let id3_major = buf[3];
    let id3_flags = buf[5];
    if (id3_major == 3 || id3_major == 4) && (id3_flags & 0x40) != 0 {
        if id3_size < 6 {
            return 0;
        }
        let mut exthdr = read_syncsafe_u32(&buf[10..14]);
        if id3_major == 3 {
            if exthdr != 6 && exthdr != 10 {
                return 0;
            }
            exthdr += 4;
        }
        if id3_size < exthdr {
            return 0;
        }
    }

    total_size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_peek_size_and_comparisons() {
        assert_eq!(StreamFormat::PEEK_SIZE, 4096);

        let default_fmt = StreamFormat::default();
        assert_eq!(default_fmt, StreamFormatType::Unsupported);
        assert_eq!(StreamFormatType::Unsupported, default_fmt);
        assert_eq!(default_fmt.as_type(), StreamFormatType::Unsupported);
        assert_eq!(default_fmt.str(), "Unsupported");

        let mp4 = StreamFormat::new(StreamFormatType::MP4);
        assert_ne!(mp4, StreamFormatType::Unknown);
        assert_eq!(mp4.to_string(), "MP4");
        assert_eq!(StreamFormat::from(StreamFormatType::MP4), mp4);
        assert_eq!(StreamFormatType::from(mp4), StreamFormatType::MP4);
    }

    #[test]
    fn mime_type_detection() {
        assert_eq!(StreamFormat::from_mime("video/mp4"), StreamFormatType::MP4);
        assert_eq!(StreamFormat::from_mime("VIDEO/MP2T"), StreamFormatType::MPEG2TS);
        assert_eq!(StreamFormat::from_mime("audio/aac"), StreamFormatType::PackedAAC);
        assert_eq!(StreamFormat::from_mime("audio/mpeg"), StreamFormatType::PackedMP3);
        assert_eq!(StreamFormat::from_mime("audio/mp3"), StreamFormatType::PackedMP3);
        assert_eq!(StreamFormat::from_mime("audio/ac3"), StreamFormatType::PackedAC3);
        assert_eq!(StreamFormat::from_mime("text/vtt"), StreamFormatType::WebVTT);
        assert_eq!(
            StreamFormat::from_mime("application/ttml+xml"),
            StreamFormatType::TTML
        );
        assert_eq!(StreamFormat::from_mime("video/webm"), StreamFormatType::WebM);
        assert_eq!(StreamFormat::from_mime("invalid"), StreamFormatType::Unknown);
    }

    #[test]
    fn byte_signature_detection() {
        let mut ts = vec![0u8; 190];
        ts[0] = 0x47;
        ts[188] = 0x47;
        assert_eq!(StreamFormat::from_bytes(&ts), StreamFormatType::MPEG2TS);

        assert_eq!(
            StreamFormat::from_bytes(b"\x00\x00\x00\x18ftypisom\x00"),
            StreamFormatType::MP4
        );
        assert_eq!(
            StreamFormat::from_bytes(&[0x1A, 0x45, 0xDF, 0xA3, 0x9F]),
            StreamFormatType::WebM
        );
        assert_eq!(
            StreamFormat::from_bytes(b"OggS\x00"),
            StreamFormatType::Ogg
        );
        assert_eq!(
            StreamFormat::from_bytes(b"WEBVTT\n\n"),
            StreamFormatType::WebVTT
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\xEF\xBB\xBFWEBVTT\t\n"),
            StreamFormatType::WebVTT
        );
        assert_eq!(
            StreamFormat::from_bytes(&[0xFF, 0xF1, 0x50, 0x80]),
            StreamFormatType::PackedAAC
        );
        assert_eq!(
            StreamFormat::from_bytes(&[0xFF, 0xFB, 0x90, 0x00, 0x00]),
            StreamFormatType::PackedMP3
        );
        assert_eq!(
            StreamFormat::from_bytes(&[0x0B, 0x77, 0x00, 0x00, 0x00]),
            StreamFormatType::PackedAC3
        );
    }

    #[test]
    fn skips_png_and_id3_wrappers() {
        // Minimal 1x0 PNG wrapper (8-byte signature + empty IEND chunk) followed by PackedAAC.
        let mut png_wrapped = Vec::new();
        png_wrapped.extend_from_slice(b"\x89PNG\r\n\x1A\n");
        png_wrapped.extend_from_slice(&0u32.to_be_bytes());
        png_wrapped.extend_from_slice(b"IEND");
        png_wrapped.extend_from_slice(&0u32.to_be_bytes()); // CRC placeholder
        png_wrapped.extend_from_slice(&[0xFF, 0xF9, 0x50, 0x80]);
        assert_eq!(
            StreamFormat::from_bytes(&png_wrapped),
            StreamFormatType::PackedAAC
        );

        // ID3v2.3 10-byte header with 4-byte payload followed by PackedAC3.
        let mut id3_wrapped = Vec::new();
        id3_wrapped.extend_from_slice(b"ID3\x03\x00\x00\x00\x00\x00\x04");
        id3_wrapped.extend_from_slice(&[0u8; 4]);
        id3_wrapped.extend_from_slice(&[0x0B, 0x77, 0x11, 0x22, 0x33]);
        assert_eq!(
            StreamFormat::from_bytes(&id3_wrapped),
            StreamFormatType::PackedAC3
        );
    }
}
