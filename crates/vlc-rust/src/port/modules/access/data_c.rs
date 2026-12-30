//! Pure-Rust port of `videolan/vlc` `modules/access/data.c` (data URL scheme access module).
//!
//! Upstream provenance:
//! - Source: `modules/access/data.c`
//! - Copyright (C) 2021 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::io::{self, SeekFrom};

use crate::prelude::*;

/// URI scheme prefix matched by `Open` in `modules/access/data.c`.
pub const DATA_URI_PREFIX: &str = "data:";

/// Suffix denoting base64-encoded payloads before the `,` separator.
pub const DATA_BASE64_SUFFIX: &str = ";base64";

/// Default PTS delay returned by `STREAM_GET_PTS_DELAY` (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Upstream module metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "data";
pub const MODULE_DESCRIPTION: &str = "data URI scheme";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "data";

/// Stream control queries handled by `Control` in `modules/access/data.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Typed reply returned by [`AccessData::control`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    Tick(VlcTick),
    ContentType(String),
    Ack,
}

/// Decoded `data:` URI access stream state (`struct access_data` in `modules/access/data.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AccessData {
    content_type: String,
    data: Vec<u8>,
    offset: usize,
}

impl AccessData {
    /// Opens a `data:` URI (`Open` in `modules/access/data.c`).
    ///
    /// Returns:
    /// - `Err(VlcError::Unsupported(_))` (`VLC_ENOTSUP`) if `url` does not begin with `"data:"`.
    /// - `Err(VlcError::InvalidArg(_))` (`VLC_EINVAL`) if the `,` payload delimiter is missing
    ///   or percent-encoding is malformed.
    pub fn open(url: &str) -> VlcResult<Self> {
        let rest = url
            .strip_prefix(DATA_URI_PREFIX)
            .ok_or_else(|| VlcError::Unsupported("URL does not use the data: scheme".into()))?;

        let (meta_part, payload_part) = rest
            .split_once(',')
            .ok_or_else(|| VlcError::InvalidArg("invalid data URL".into()))?;

        let decoded_uri = uri_decode_bytes(payload_part)?;

        let (type_slice, is_base64) = match meta_part.strip_suffix(DATA_BASE64_SUFFIX) {
            Some(stripped) => (stripped, true),
            None => (meta_part, false),
        };

        let data = if is_base64 {
            b64_decode_binary(&decoded_uri)
        } else {
            decoded_uri
        };

        Ok(Self {
            content_type: type_slice.to_owned(),
            data,
            offset: 0,
        })
    }

    /// Reads up to `buf.len()` bytes from the current offset (`Read` in `modules/access/data.c`).
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        debug_assert!(self.offset <= self.data.len());
        let avail = self.data.len().saturating_sub(self.offset);
        let to_copy = buf.len().min(avail);
        buf[..to_copy].copy_from_slice(&self.data[self.offset..self.offset + to_copy]);
        self.offset += to_copy;
        to_copy
    }

    /// Seeks to `position`, clamped to the decoded payload length (`Seek` in `modules/access/data.c`).
    pub fn seek(&mut self, position: u64) -> VlcResult<()> {
        let clamped = position.min(self.data.len() as u64) as usize;
        self.offset = clamped;
        Ok(())
    }

    /// Handles stream control queries (`Control` in `modules/access/data.c`).
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(true)),
            StreamQuery::GetSize => Ok(StreamControlValue::Size(self.data.len() as u64)),
            StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY)),
            StreamQuery::GetContentType => {
                Ok(StreamControlValue::ContentType(self.content_type.clone()))
            }
            StreamQuery::SetPauseState(_) => Ok(StreamControlValue::Ack),
            StreamQuery::Unsupported(code) => {
                Err(VlcError::Unsupported(format!("unsupported stream query: {code}")))
            }
        }
    }

    /// Releases the decoded buffer (`Close` in `modules/access/data.c`).
    pub fn close(mut self) {
        self.data.clear();
        self.offset = 0;
    }

    /// Returns the parsed media type without any `;base64` suffix.
    pub fn content_type(&self) -> &str {
        &self.content_type
    }

    /// Returns the total decoded byte length (`STREAM_GET_SIZE`).
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the decoded payload is empty.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the current read offset in bytes.
    pub fn offset(&self) -> usize {
        self.offset
    }

    /// Returns the remaining unread bytes.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    /// Returns an immutable slice of the full decoded payload.
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

impl io::Read for AccessData {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Ok(AccessData::read(self, buf))
    }
}

impl io::Seek for AccessData {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let len_i128 = self.data.len() as i128;
        let target: i128 = match pos {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::End(off) => len_i128 + off as i128,
            SeekFrom::Current(off) => (self.offset as i128) + off as i128,
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot seek before start of data stream",
            ));
        }
        let clamped = (target.min(len_i128)) as u64;
        let _ = AccessData::seek(self, clamped);
        Ok(self.offset as u64)
    }
}

/// Converts a single ASCII hex digit into its `0..=15` nibble (`hex_to_char` in `src/text/url.c`).
const fn hex_to_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Percent-decodes a URI payload (`vlc_uri_decode_duplicate` in `src/text/url.c`).
pub fn uri_decode_bytes(input: &str) -> VlcResult<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "incomplete percent-encoding in data URL".into(),
                ));
            }
            let hi = hex_to_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoding".into())
            })?;
            let lo = hex_to_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in percent-encoding".into())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    Ok(out)
}

/// Base64 decoding table matching `vlc_b64_decode_binary_to_buffer` in `src/text/strings.c`.
const B64_TABLE: [i8; 256] = [
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 00-0F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 10-1F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, 62, -1, -1, -1, 63, // 20-2F
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, -1, -1, -1, -1, -1, -1, // 30-3F
    -1,  0,  1,  2,  3,  4,  5,  6,  7,  8,  9, 10, 11, 12, 13, 14, // 40-4F
    15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, -1, -1, -1, -1, -1, // 50-5F
    -1, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, // 60-6F
    41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, -1, -1, -1, -1, -1, // 70-7F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 80-8F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // 90-9F
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // A0-AF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // B0-BF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // C0-CF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // D0-DF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // E0-EF
    -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, // F0-FF
];

/// Decodes a base64 byte slice using VLC's `vlc_b64_decode_binary_to_buffer` algorithm.
pub fn b64_decode_binary(src: &[u8]) -> Vec<u8> {
    let max_out = src.len() - (src.len() / 4);
    let mut out = Vec::with_capacity(max_out);
    let mut prev: u8 = 0;
    let mut shift: u8 = 0;

    for &byte in src {
        if out.len() >= max_out {
            break;
        }
        let cur = B64_TABLE[byte as usize];
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            out.push((prev << shift) | (cur_u8 >> (6 - shift)));
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_plain_percent_encoded_and_read_seek() {
        let mut acc = AccessData::open("data:text/plain;charset=utf-8,Hello%2C%20VLC%21")
            .expect("valid plain data URI");

        assert_eq!(acc.content_type(), "text/plain;charset=utf-8");
        assert_eq!(acc.len(), 11);
        assert_eq!(acc.as_bytes(), b"Hello, VLC!");

        let mut buf = [0u8; 5];
        assert_eq!(acc.read(&mut buf), 5);
        assert_eq!(&buf, b"Hello");
        assert_eq!(acc.offset(), 5);
        assert_eq!(acc.remaining(), 6);

        acc.seek(7).unwrap();
        let mut tail = [0u8; 16];
        assert_eq!(acc.read(&mut tail), 4);
        assert_eq!(&tail[..4], b"VLC!");

        // Seeking past EOF clamps to stream length.
        acc.seek(9999).unwrap();
        assert_eq!(acc.offset(), 11);
        assert_eq!(acc.read(&mut tail), 0);
    }

    #[test]
    fn open_base64_strips_suffix_and_decodes_binary() {
        let mut acc = AccessData::open("data:application/octet-stream;base64,SGVsbG8%3D")
            .expect("valid base64 data URI with percent-encoded padding");

        assert_eq!(acc.content_type(), "application/octet-stream");
        assert_eq!(acc.as_bytes(), b"Hello");
        assert_eq!(
            acc.control(StreamQuery::GetContentType).unwrap(),
            StreamControlValue::ContentType("application/octet-stream".into())
        );
        assert_eq!(
            acc.control(StreamQuery::GetSize).unwrap(),
            StreamControlValue::Size(5)
        );

        let anonymous_b64 = AccessData::open("data:;base64,AQID").unwrap();
        assert_eq!(anonymous_b64.content_type(), "");
        assert_eq!(anonymous_b64.as_bytes(), &[1, 2, 3]);
    }

    #[test]
    fn control_queries_and_error_cases() {
        let mut acc = AccessData::open("data:,abc").unwrap();

        assert_eq!(
            acc.control(StreamQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            acc.control(StreamQuery::CanFastSeek).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            acc.control(StreamQuery::CanPause).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            acc.control(StreamQuery::CanControlPace).unwrap(),
            StreamControlValue::Bool(true)
        );
        assert_eq!(
            acc.control(StreamQuery::GetPtsDelay).unwrap(),
            StreamControlValue::Tick(DEFAULT_PTS_DELAY)
        );
        assert_eq!(
            acc.control(StreamQuery::SetPauseState(true)).unwrap(),
            StreamControlValue::Ack
        );
        assert!(matches!(
            acc.control(StreamQuery::Unsupported(-1)),
            Err(VlcError::Unsupported(_))
        ));

        assert!(matches!(
            AccessData::open("http://example.com"),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            AccessData::open("data:text/plain"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            AccessData::open("data:,bad%2Gescape"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            AccessData::open("data:,truncated%2"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn std_io_read_and_seek_interop() {
        use std::io::{Read, Seek};

        let mut acc = AccessData::open("data:,0123456789").unwrap();
        assert_eq!(Seek::seek(&mut acc, SeekFrom::End(-3)).unwrap(), 7);

        let mut out = String::new();
        Read::read_to_string(&mut acc, &mut out).unwrap();
        assert_eq!(out, "789");

        assert_eq!(Seek::seek(&mut acc, SeekFrom::Current(-10)).unwrap(), 0);
        let err = Seek::seek(&mut acc, SeekFrom::Start(0))
            .and_then(|_| Seek::seek(&mut acc, SeekFrom::Current(-1)));
        assert!(err.is_err());

        acc.close();
    }
}
