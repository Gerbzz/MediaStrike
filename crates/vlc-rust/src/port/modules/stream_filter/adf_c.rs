//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/adf.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_filter/adf.c` ("ADF stream filter")
//! - Copyright (C) 2016 VideoLAN Authors
//! - Author: Tristan Matthews <tmatth@videolan.org>
//! - Based on `record.c` by Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! The ADF stream filter decodes `.adf` audio streams (used by Grand Theft Auto:
//! Vice City) by XOR-ing every byte read from the underlying stream with
//! [`ADF_XOR_MASK`] (`34` / `0x22`), after probing for the XOR-obfuscated
//! `"ID3"` tag header (`[0x6B, 0x66, 0x11]`).

use std::io::{self, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module shortname (`set_shortname("adf")`).
pub const ADF_SHORTNAME: &str = "adf";

/// Module capability (`set_capability("stream_filter", 330)`).
pub const ADF_CAPABILITY: &str = "stream_filter";

/// Module capability priority (`330`).
pub const ADF_PRIORITY: i32 = 330;

/// Module description (`N_("ADF stream filter")`).
pub const ADF_DESCRIPTION: &str = "ADF stream filter";

/// Required filename extension when probing is not forced.
pub const ADF_EXTENSION: &str = ".adf";

/// Single-byte XOR mask applied to every byte of an ADF stream (`34`).
pub const ADF_XOR_MASK: u8 = 34;

/// Number of bytes peeked from the upstream header during [`AdfStreamFilter::open`].
pub const ADF_PROBE_LEN: usize = 3;

/// Expected XOR-encoded `"ID3"` tag header (`b"ID3"` XOR `34` = `[0x6B, 0x66, 0x11]`).
pub const ADF_ID3_MAGIC: [u8; ADF_PROBE_LEN] = [0x6B, 0x66, 0x11];

/// Stream control queries forwarded to the upstream via [`AdfStreamFilter::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum AdfStreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
    Custom { query: i32, arg: VlcValue },
}

/// Responses returned by an upstream for [`AdfStreamQuery`].
#[derive(Debug, Clone, PartialEq)]
pub enum AdfStreamReply {
    Bool(bool),
    Size(Option<u64>),
    Tick(VlcTick),
    Text(Option<String>),
    Ack,
    Value(VlcValue),
}

/// Underlying stream abstraction consumed by [`AdfStreamFilter`].
pub trait AdfUpstream {
    /// Reads up to `buf.len()` bytes into `buf`, returning `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Peeks up to `len` bytes from the current position without advancing it.
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Seeks to absolute byte offset `offset` from the start of the stream.
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Forwards a stream control query (`vlc_stream_vaControl`).
    fn control(&mut self, query: AdfStreamQuery) -> VlcResult<AdfStreamReply>;
}

/// Adapter wrapping any `std::io::Read + std::io::Seek` stream as an [`AdfUpstream`].
#[derive(Debug, Clone)]
pub struct IoStreamAdapter<T> {
    inner: T,
    size: Option<u64>,
}

impl<T> IoStreamAdapter<T> {
    /// Creates a new adapter with an unknown stream size.
    pub fn new(inner: T) -> Self {
        Self { inner, size: None }
    }

    /// Creates a new adapter with a known stream byte size for `GetSize` queries.
    pub fn with_size(inner: T, size: u64) -> Self {
        Self {
            inner,
            size: Some(size),
        }
    }

    /// Returns a shared reference to the wrapped stream.
    pub fn inner(&self) -> &T {
        &self.inner
    }

    /// Returns a mutable reference to the wrapped stream.
    pub fn inner_mut(&mut self) -> &mut T {
        &mut self.inner
    }

    /// Consumes the adapter and returns the wrapped stream.
    pub fn into_inner(self) -> T {
        self.inner
    }
}

impl<T: Read + Seek> AdfUpstream for IoStreamAdapter<T> {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let saved_pos = self
            .inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let mut out = vec![0u8; len];
        let mut total = 0usize;
        while total < len {
            match self.inner.read(&mut out[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    let _ = self.inner.seek(SeekFrom::Start(saved_pos));
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        self.inner
            .seek(SeekFrom::Start(saved_pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        out.truncate(total);
        Ok(out)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn control(&mut self, query: AdfStreamQuery) -> VlcResult<AdfStreamReply> {
        match query {
            AdfStreamQuery::CanSeek
            | AdfStreamQuery::CanFastSeek
            | AdfStreamQuery::CanPause
            | AdfStreamQuery::CanControlPace => Ok(AdfStreamReply::Bool(true)),
            AdfStreamQuery::GetSize => Ok(AdfStreamReply::Size(self.size)),
            AdfStreamQuery::GetPtsDelay => Ok(AdfStreamReply::Tick(VLC_TICK_INVALID)),
            AdfStreamQuery::GetContentType => Ok(AdfStreamReply::Text(None)),
            AdfStreamQuery::SetPauseState(_) => Ok(AdfStreamReply::Ack),
            AdfStreamQuery::Custom { query, .. } => Err(VlcError::Unsupported(format!(
                "unsupported stream control query: {query}"
            ))),
        }
    }
}

/// Checks whether `url` matches the `.adf` extension rule from `Open()`:
/// `strrchr(url, '.')` followed by `strncmp(ext, ".adf", 4) == 0`.
pub fn has_adf_extension(url: &str) -> bool {
    url.rfind('.')
        .is_some_and(|dot_idx| url[dot_idx..].starts_with(ADF_EXTENSION))
}

/// Checks whether `peek` starts with the XOR-encoded `"ID3"` magic bytes (`[0x6B, 0x66, 0x11]`).
pub fn is_adf_magic(peek: &[u8]) -> bool {
    peek.len() >= ADF_PROBE_LEN && peek[..ADF_PROBE_LEN] == ADF_ID3_MAGIC
}

/// Applies [`ADF_XOR_MASK`] (`34`) to a single byte.
#[inline]
pub const fn xor_adf_byte(byte: u8) -> u8 {
    byte ^ ADF_XOR_MASK
}

/// XOR-decodes (or encodes) `buf` in place using [`ADF_XOR_MASK`] (`34`).
pub fn xor_adf_buffer(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        *b ^= ADF_XOR_MASK;
    }
}

/// Pure-Rust stream filter equivalent of `modules/stream_filter/adf.c`.
#[derive(Debug, Clone)]
pub struct AdfStreamFilter<S> {
    upstream: S,
    url: Option<String>,
    forced: bool,
}

impl<S: AdfUpstream> AdfStreamFilter<S> {
    /// Probes and opens an ADF stream filter (`Open()` in `modules/stream_filter/adf.c`).
    ///
    /// When `force` is `false`, `url` must be `Some` and pass [`has_adf_extension`].
    /// In all cases, at least 3 bytes are peeked from `upstream` and checked against
    /// [`ADF_ID3_MAGIC`].
    pub fn open(mut upstream: S, url: Option<&str>, force: bool) -> VlcResult<Self> {
        if !force {
            let Some(u) = url else {
                return Err(VlcError::Generic(
                    "missing stream URL for non-forced ADF probe".to_string(),
                ));
            };
            if !has_adf_extension(u) {
                return Err(VlcError::Generic(format!(
                    "URL does not have .adf extension: {u}"
                )));
            }
        }

        let peek = upstream.peek(ADF_PROBE_LEN)?;
        if !is_adf_magic(&peek) {
            return Err(VlcError::Generic(
                "stream header does not match XOR-encoded ID3 magic".to_string(),
            ));
        }

        Ok(Self {
            upstream,
            url: url.map(str::to_owned),
            forced: force,
        })
    }

    /// Reads bytes from the upstream and XOR-decodes them in place (`Read()`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self.upstream.read(buf)?;
        if n == 0 {
            return Ok(0);
        }
        xor_adf_buffer(&mut buf[..n]);
        Ok(n)
    }

    /// Seeks the upstream to absolute byte `offset` (`Seek()`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.upstream.seek(offset)
    }

    /// Forwards a stream control query to the upstream (`Control()`).
    pub fn control(&mut self, query: AdfStreamQuery) -> VlcResult<AdfStreamReply> {
        self.upstream.control(query)
    }

    /// Returns the URL passed to [`Self::open`], if any.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Returns whether probing was forced (`p_stream->obj.force`).
    pub fn is_forced(&self) -> bool {
        self.forced
    }

    /// Returns a shared reference to the underlying stream.
    pub fn upstream(&self) -> &S {
        &self.upstream
    }

    /// Returns a mutable reference to the underlying stream.
    pub fn upstream_mut(&mut self) -> &mut S {
        &mut self.upstream
    }

    /// Consumes the filter and returns the underlying stream.
    pub fn into_inner(self) -> S {
        self.upstream
    }
}

impl<S: AdfUpstream> Read for AdfStreamFilter<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        AdfStreamFilter::read(self, buf).map_err(|e| io::Error::other(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn encode_adf(plain: &[u8]) -> Vec<u8> {
        let mut out = plain.to_vec();
        xor_adf_buffer(&mut out);
        out
    }

    #[test]
    fn test_constants_and_id3_xor() {
        assert_eq!(ADF_SHORTNAME, "adf");
        assert_eq!(ADF_CAPABILITY, "stream_filter");
        assert_eq!(ADF_PRIORITY, 330);
        assert_eq!(ADF_XOR_MASK, 34);
        assert_eq!(ADF_ID3_MAGIC, [0x6B, 0x66, 0x11]);

        let mut magic = ADF_ID3_MAGIC;
        xor_adf_buffer(&mut magic);
        assert_eq!(&magic, b"ID3");
        assert_eq!(xor_adf_byte(b'I'), 0x6B);
        assert_eq!(xor_adf_byte(0x6B), b'I');
    }

    #[test]
    fn test_url_extension_probing() {
        assert!(has_adf_extension("file:///audio/flashfm.adf"));
        assert!(has_adf_extension("http://example.com/track.adf?v=1"));
        assert!(!has_adf_extension("file:///audio/flashfm.mp3"));
        assert!(!has_adf_extension("file:///audio/flashfm.ad"));
        assert!(!has_adf_extension("no_extension"));
        assert!(!has_adf_extension(""));
    }

    #[test]
    fn test_open_validation_and_force() {
        let valid_encoded = encode_adf(b"ID3\x03\x00test");

        // Missing URL without force fails.
        assert!(AdfStreamFilter::open(
            IoStreamAdapter::new(Cursor::new(valid_encoded.clone())),
            None,
            false,
        )
        .is_err());

        // Wrong extension without force fails.
        assert!(AdfStreamFilter::open(
            IoStreamAdapter::new(Cursor::new(valid_encoded.clone())),
            Some("file:///song.mp3"),
            false,
        )
        .is_err());

        // Short header (< 3 bytes) fails even if forced.
        assert!(AdfStreamFilter::open(
            IoStreamAdapter::new(Cursor::new(vec![0x6B, 0x66])),
            Some("file:///song.adf"),
            true,
        )
        .is_err());

        // Wrong magic bytes fail even if forced.
        assert!(AdfStreamFilter::open(
            IoStreamAdapter::new(Cursor::new(b"ID3".to_vec())),
            None,
            true,
        )
        .is_err());

        // Valid magic with force=true and no URL succeeds.
        let filter = AdfStreamFilter::open(
            IoStreamAdapter::new(Cursor::new(valid_encoded)),
            None,
            true,
        )
        .expect("forced open with valid magic should succeed");
        assert!(filter.is_forced());
        assert_eq!(filter.url(), None);
    }

    #[test]
    fn test_read_seek_and_eof() {
        let plaintext = b"ID3\x03\x00hello adf stream";
        let encoded = encode_adf(plaintext);
        let upstream = IoStreamAdapter::with_size(Cursor::new(encoded), plaintext.len() as u64);

        let mut filter = AdfStreamFilter::open(upstream, Some("vc_emotion.adf"), false)
            .expect("open should succeed");
        assert_eq!(filter.url(), Some("vc_emotion.adf"));
        assert!(!filter.is_forced());

        let mut decoded = Vec::new();
        Read::read_to_end(&mut filter, &mut decoded).expect("read_to_end should succeed");
        assert_eq!(decoded.as_slice(), plaintext);

        // Subsequent read at EOF returns 0.
        let mut eof_buf = [0u8; 8];
        assert_eq!(filter.read(&mut eof_buf).expect("EOF read"), 0);

        // Seek back to offset 3 and verify partial read.
        filter.seek(3).expect("seek should succeed");
        let mut slice_buf = [0u8; 7];
        let n = filter.read(&mut slice_buf).expect("partial read");
        assert_eq!(n, 7);
        assert_eq!(&slice_buf, b"\x03\x00hello");
    }

    #[test]
    fn test_control_forwarding() {
        let encoded = encode_adf(b"ID3payload");
        let upstream = IoStreamAdapter::with_size(Cursor::new(encoded), 10);
        let mut filter =
            AdfStreamFilter::open(upstream, Some("test.adf"), false).expect("open should succeed");

        assert_eq!(
            filter.control(AdfStreamQuery::CanSeek),
            Ok(AdfStreamReply::Bool(true))
        );
        assert_eq!(
            filter.control(AdfStreamQuery::GetSize),
            Ok(AdfStreamReply::Size(Some(10)))
        );
        assert_eq!(
            filter.control(AdfStreamQuery::SetPauseState(true)),
            Ok(AdfStreamReply::Ack)
        );
        assert!(matches!(
            filter.control(AdfStreamQuery::Custom {
                query: 999,
                arg: VlcValue::Void
            }),
            Err(VlcError::Unsupported(_))
        ));
    }
}
