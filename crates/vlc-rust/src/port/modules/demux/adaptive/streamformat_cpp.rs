//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/StreamFormat.cpp`
//! (and its header interface `modules/demux/adaptive/StreamFormat.hpp`).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Adaptive stream container/elementary format (`adaptive::StreamFormat::Type`).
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

/// Alias mirroring C++ `StreamFormat::Type`.
pub type Type = StreamFormatType;

/// Maximum peek buffer size used to probe a stream's format (`StreamFormat::PEEK_SIZE`).
pub const PEEK_SIZE: usize = 4096;

/// Adaptive stream format classifier (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    format_type: StreamFormatType,
}

impl StreamFormat {
    /// Maximum number of bytes needed to probe stream format (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = PEEK_SIZE;

    /// Constructs a `StreamFormat` from an explicit [`StreamFormatType`].
    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    /// Constructs a `StreamFormat` from a MIME type string (case-insensitive).
    pub fn from_mime(mimetype: &str) -> Self {
        let mime = mimetype.to_ascii_lowercase();
        let format_type = match mime.find('/') {
            Some(pos) => match &mime[pos + 1..] {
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

    /// Probes raw stream header bytes to identify the [`StreamFormat`].
    pub fn from_bytes(mut data: &[u8]) -> Self {
        let mut format_type = StreamFormatType::Unknown;

        // Skip PNG junk (e.g. cover art or HLS image-prefixed segments)
        const PNG_SIG: &[u8; 8] = b"\x89PNG\x0D\x0A\x1A\x0A";
        let iend = VlcFourcc::from_bytes(*b"IEND");
        if data.len() >= 20 && data.starts_with(PNG_SIG) {
            data = &data[8..];
            while data.len() >= 12 {
                let chunk = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let cktype = VlcFourcc::from_bytes([data[4], data[5], data[6], data[7]]);
                if chunk > data.len() - 12 {
                    break;
                }
                data = &data[chunk + 12..];
                if cktype == iend {
                    break;
                }
            }
        }

        // Skip ID3 tags if any
        while id3tag_is_tag(data, false) {
            let tagsize = id3tag_parse(data, |_tag, _frame| Err(VlcError::Generic(String::new())));
            if tagsize >= data.len() || tagsize == 0 {
                return Self { format_type };
            }
            data = &data[tagsize..];
        }

        let sz = data.len();
        if sz > 188 && data[0] == 0x47 && data[188] == 0x47 {
            format_type = StreamFormatType::MPEG2TS;
        } else if sz > 8
            && matches!(
                &data[4..8],
                b"ftyp" | b"moov" | b"moof" | b"emsg"
            )
        {
            format_type = StreamFormatType::MP4;
        } else if is_webvtt(data) {
            format_type = StreamFormatType::WebVTT;
        } else if sz > 4 && data.starts_with(b"\x1A\x45\xDF\xA3") {
            format_type = StreamFormatType::WebM;
        } else if sz > 4 && data.starts_with(b"OggS") {
            format_type = StreamFormatType::Ogg;
        } else {
            // Check Packet Audio formats
            // It MUST have ID3 header, but HLS spec is an oxymoron
            if sz > 3 && (data.starts_with(b"\xFF\xF1") || data.starts_with(b"\xFF\xF9")) {
                format_type = StreamFormatType::PackedAAC;
            } else if sz > 4 && data[0] == 0xFF && (data[1] & 0xE6) > 0xE0 {
                format_type = StreamFormatType::PackedMP3;
            } else if sz > 4 && data[0] == 0x0b && data[1] == 0x77 {
                format_type = StreamFormatType::PackedAC3;
            }
        }

        Self { format_type }
    }

    /// Returns the underlying [`StreamFormatType`].
    pub const fn format_type(self) -> StreamFormatType {
        self.format_type
    }

    /// Returns the human-readable name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self.format_type {
            StreamFormatType::MPEG2TS => "TS",
            StreamFormatType::MP4 => "MP4",
            StreamFormatType::WebVTT => "WebVTT",
            StreamFormatType::TTML => "Timed Text",
            StreamFormatType::PackedAAC => "Packed AAC",
            StreamFormatType::PackedMP3 => "Packed MP3",
            StreamFormatType::PackedAC3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(format_type: StreamFormatType) -> Self {
        Self::new(format_type)
    }
}

impl From<StreamFormat> for StreamFormatType {
    fn from(format: StreamFormat) -> Self {
        format.format_type
    }
}

impl PartialEq<StreamFormatType> for StreamFormat {
    fn eq(&self, other: &StreamFormatType) -> bool {
        self.format_type == *other
    }
}

impl PartialEq<StreamFormat> for StreamFormatType {
    fn eq(&self, other: &StreamFormat) -> bool {
        *self == other.format_type
    }
}

fn is_webvtt(data: &[u8]) -> bool {
    // Match optional U+FEFF UTF-8 BOM followed by "WEBVTT" and whitespace/newline
    const WEBVTT: [u8; 9] = [0xEF, 0xBB, 0xBF, 0x57, 0x45, 0x42, 0x56, 0x54, 0x54];
    for i in [3usize, 0usize] {
        let prefix_len = 9 - i;
        if data.len() > 10 - i
            && data[..prefix_len] == WEBVTT[i..]
            && matches!(data[prefix_len], b'\n' | b'\r' | b' ' | b'\t')
        {
            return true;
        }
    }
    false
}

fn id3tag_read_size(buf: &[u8], syncsafe: bool) -> u32 {
    let raw = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
    if !syncsafe {
        return raw;
    }
    (u32::from(buf[3]) & 0x7F)
        | ((u32::from(buf[2]) & 0x7F) << 7)
        | ((u32::from(buf[1]) & 0x7F) << 14)
        | ((u32::from(buf[0]) & 0x7F) << 21)
}

fn id3tag_is_tag(buf: &[u8], footer: bool) -> bool {
    let sig = if footer { b"3DI" } else { b"ID3" };
    buf.len() >= 10
        && &buf[..3] == sig
        && buf[3] < 0xFF
        && buf[4] < 0xFF
        && (u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]) & 0x8080_8080) == 0
}

fn id3tag_parse<F>(peek: &[u8], mut callback: F) -> usize
where
    F: FnMut(VlcFourcc, &[u8]) -> VlcResult<()>,
{
    if !id3tag_is_tag(peek, false) {
        return 0;
    }

    let id3_size = id3tag_read_size(&peek[6..10], true) as usize;
    if id3_size > peek.len() - 10 {
        return 0;
    }

    let mut total_size = match id3_size.checked_add(10) {
        Some(v) => v,
        None => return 0,
    };

    if peek.len() > total_size && id3tag_is_tag(&peek[total_size..], true) {
        total_size += 10;
    }

    let id3_major = peek[3];
    let id3_flags = peek[5];
    let mut frame = &peek[10..10 + id3_size];

    if (id3_major == 3 || id3_major == 4) && (id3_flags & 0x40) != 0 {
        if frame.len() < 6 {
            return 0;
        }
        let mut exthdr = id3tag_read_size(&frame[..4], true) as usize;
        if id3_major == 3 {
            if exthdr != 6 && exthdr != 10 {
                return 0;
            }
            exthdr += 4;
        }
        if frame.len() < exthdr {
            return 0;
        }
        frame = &frame[exthdr..];
    }

    while frame.len() > 10 {
        let tagname = VlcFourcc::from_bytes([frame[0], frame[1], frame[2], frame[3]]);
        let framesize = id3tag_read_size(&frame[4..8], id3_major != 3) as usize;
        if framesize > frame.len() - 10 {
            break;
        }
        if framesize != 0 && callback(tagname, &frame[10..10 + framesize]).is_err() {
            break;
        }
        frame = &frame[10 + framesize..];
    }

    total_size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mime_detection_and_display_strings() {
        assert_eq!(StreamFormat::from_mime("video/MP4"), StreamFormatType::MP4);
        assert_eq!(StreamFormat::from_mime("audio/aac").as_str(), "Packed AAC");
        assert_eq!(StreamFormat::from_mime("audio/mpeg"), StreamFormatType::PackedMP3);
        assert_eq!(StreamFormat::from_mime("audio/mp3"), StreamFormatType::PackedMP3);
        assert_eq!(StreamFormat::from_mime("audio/ac3").as_str(), "Packed AC-3");
        assert_eq!(StreamFormat::from_mime("video/mp2t").as_str(), "TS");
        assert_eq!(StreamFormat::from_mime("text/vtt"), StreamFormatType::WebVTT);
        assert_eq!(
            StreamFormat::from_mime("application/ttml+xml").as_str(),
            "Timed Text"
        );
        assert_eq!(StreamFormat::from_mime("video/webm"), StreamFormatType::WebM);
        assert_eq!(StreamFormat::from_mime("application/octet-stream"), StreamFormatType::Unknown);
        assert_eq!(StreamFormat::default(), StreamFormatType::Unsupported);
    }

    #[test]
    fn container_and_packet_audio_probing() {
        let mut ts = vec![0u8; 190];
        ts[0] = 0x47;
        ts[188] = 0x47;
        assert_eq!(StreamFormat::from_bytes(&ts), StreamFormatType::MPEG2TS);

        assert_eq!(
            StreamFormat::from_bytes(b"\x00\x00\x00\x18ftypisom"),
            StreamFormatType::MP4
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\x1A\x45\xDF\xA3\x93"),
            StreamFormatType::WebM
        );
        assert_eq!(
            StreamFormat::from_bytes(b"OggS\x00"),
            StreamFormatType::Ogg
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\xFF\xF1\x50\x80"),
            StreamFormatType::PackedAAC
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\xFF\xFB\x90\x00\x00"),
            StreamFormatType::PackedMP3
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\x0b\x77\x00\x00\x00"),
            StreamFormatType::PackedAC3
        );
    }

    #[test]
    fn webvtt_with_and_without_bom() {
        assert_eq!(
            StreamFormat::from_bytes(b"WEBVTT\n\n"),
            StreamFormatType::WebVTT
        );
        assert_eq!(
            StreamFormat::from_bytes(b"\xEF\xBB\xBFWEBVTT \r\n"),
            StreamFormatType::WebVTT
        );
        // Missing trailing whitespace/newline or too short
        assert_eq!(
            StreamFormat::from_bytes(b"WEBVTT"),
            StreamFormatType::Unknown
        );
        assert_eq!(
            StreamFormat::from_bytes(b"WEBVTTX\n"),
            StreamFormatType::Unknown
        );
    }

    #[test]
    fn skips_png_and_id3_prefixes() {
        // 8-byte PNG signature + 0-payload IEND chunk (12 bytes) + 5-byte OggS payload
        let mut png_wrapped = Vec::new();
        png_wrapped.extend_from_slice(b"\x89PNG\x0D\x0A\x1A\x0A");
        png_wrapped.extend_from_slice(&0u32.to_be_bytes());
        png_wrapped.extend_from_slice(b"IEND");
        png_wrapped.extend_from_slice(&0u32.to_be_bytes());
        png_wrapped.extend_from_slice(b"OggS\x00");
        assert_eq!(StreamFormat::from_bytes(&png_wrapped), StreamFormatType::Ogg);

        // ID3v2.3 header with syncsafe size = 4, followed by PackedAAC
        let mut id3_wrapped = Vec::new();
        id3_wrapped.extend_from_slice(b"ID3\x03\x00\x00\x00\x00\x00\x04");
        id3_wrapped.extend_from_slice(b"\x00\x00\x00\x00");
        id3_wrapped.extend_from_slice(b"\xFF\xF9\x50\x80");
        assert_eq!(
            StreamFormat::from_bytes(&id3_wrapped),
            StreamFormatType::PackedAAC
        );

        // Truncated ID3 tag -> Unknown
        assert_eq!(
            StreamFormat::from_bytes(b"ID3\x03\x00\x00\x00\x00\x00\x20\x00"),
            StreamFormatType::Unknown
        );
    }
}
