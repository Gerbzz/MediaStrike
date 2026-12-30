//! Pure-Rust port of `videolan/vlc` `modules/access/http/chunked.c`
//! (HTTP 1.1 chunked transfer encoding).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/http/chunked.c`
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Arbitrary per-read buffer size used by `vlc_chunked_read` (`size = 1536`).
pub const VLC_CHUNKED_READ_SIZE: usize = 1536;

/// Opaque HTTP message header placeholder corresponding to `struct vlc_http_msg`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHttpMsg;

/// Transport abstraction mirroring `vlc_tls_t` operations required by HTTP/1.1
/// chunked transfer encoding (`vlc_tls_Read`, `vlc_tls_Write`, `vlc_tls_GetLine`).
pub trait VlcTls {
    /// Dequeues bytes from the transport stream.
    ///
    /// When `waitall` is `true`, implementations should fill `buf` unless EOF or
    /// an error occurs first. Returning `Ok(0)` indicates end-of-stream.
    fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize>;

    /// Writes `buf` to the transport stream and returns the number of bytes written.
    fn write(&mut self, buf: &[u8]) -> VlcResult<usize>;

    /// Dequeues one text line terminated by `\n` (with optional preceding `\r`),
    /// stripping the line ending. Returns `Ok(None)` on EOF/protocol failure.
    fn get_line(&mut self) -> VlcResult<Option<String>> {
        let mut bytes = Vec::new();
        let mut byte = [0u8; 1];

        loop {
            match self.read(&mut byte, true)? {
                0 => return Ok(None),
                _ => {
                    if byte[0] == b'\n' {
                        if bytes.last() == Some(&b'\r') {
                            bytes.pop();
                        }
                        let line = String::from_utf8(bytes).map_err(|_| {
                            VlcError::Io("invalid UTF-8 in HTTP chunk header line".to_string())
                        })?;
                        return Ok(Some(line));
                    }
                    bytes.push(byte[0]);
                }
            }
        }
    }
}

/// HTTP stream interface mirroring `struct vlc_http_stream` and
/// `struct vlc_http_stream_cbs`.
pub trait VlcHttpStream {
    /// Reads the next message header (`vlc_http_stream_read_headers`).
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>>;

    /// Writes payload data (`vlc_http_stream_write`).
    fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize>;

    /// Reads the next payload block (`vlc_http_stream_read`).
    ///
    /// Returns `Ok(Some(frame))` for data, `Ok(None)` at clean end-of-stream,
    /// or `Err(...)` (mirroring `vlc_http_error`) on fatal stream error.
    fn read(&mut self) -> VlcResult<Option<VlcFrame>>;

    /// Closes the stream (`vlc_http_stream_close`).
    ///
    /// When `abort` is `true`, the underlying connection must not be reused.
    fn close(&mut self, abort: bool);
}

/// Writes an HTTP/1.1 chunked payload segment (and optional terminating zero
/// chunk when `eos` is `true`) to `tls`.
///
/// Mirrors `vlc_https_chunked_write(struct vlc_tls *tls, const void *base, size_t len, bool eos)`.
pub fn vlc_https_chunked_write<T: VlcTls + ?Sized>(
    tls: &mut T,
    data: &[u8],
    eos: bool,
) -> VlcResult<usize> {
    let len = data.len();
    if len > 0 {
        let hdr = format!("{len:x}\r\n");
        let hdr_bytes = hdr.as_bytes();
        if tls.write(hdr_bytes)? < hdr_bytes.len() {
            return Err(VlcError::Io("short write on HTTP chunk header".to_string()));
        }
        if tls.write(data)? < len {
            return Err(VlcError::Io("short write on HTTP chunk payload".to_string()));
        }
        if tls.write(b"\r\n")? < 2 {
            return Err(VlcError::Io(
                "short write on HTTP chunk CRLF terminator".to_string(),
            ));
        }
    }

    if eos && tls.write(b"0\r\n\r\n")? < 5 {
        return Err(VlcError::Io(
            "short write on HTTP chunked end-of-stream marker".to_string(),
        ));
    }

    Ok(len)
}

/// Parses a hexadecimal HTTP/1.1 chunk size line, ignoring optional `;...`
/// chunk extensions and rejecting the `u64::MAX` (`UINTMAX_MAX`) sentinel.
pub fn parse_chunk_size(line: &str) -> VlcResult<u64> {
    let hex_part = match line.split_once(';') {
        Some((size, _ext)) => size,
        None => line,
    };

    if hex_part.is_empty() || !hex_part.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(VlcError::Io(format!("invalid HTTP chunk size: {line:?}")));
    }

    let chunk_len = u64::from_str_radix(hex_part, 16)
        .map_err(|_| VlcError::Io(format!("HTTP chunk size overflow: {line:?}")))?;

    if chunk_len == u64::MAX {
        return Err(VlcError::Io(
            "HTTP chunk size equals UINTMAX_MAX sentinel".to_string(),
        ));
    }

    Ok(chunk_len)
}

/// HTTP/1.1 chunked decoding stream wrapping a parent [`VlcHttpStream`] and a
/// [`VlcTls`] transport.
///
/// Mirrors `struct vlc_chunked_stream` from `modules/access/http/chunked.c`.
pub struct VlcChunkedStream<P, T> {
    parent: Option<P>,
    tls: T,
    chunk_length: u64,
    eof: bool,
    error: bool,
}

impl<P, T> fmt::Debug for VlcChunkedStream<P, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcChunkedStream")
            .field("has_parent", &self.parent.is_some())
            .field("chunk_length", &self.chunk_length)
            .field("eof", &self.eof)
            .field("error", &self.error)
            .finish()
    }
}

impl<P, T> VlcChunkedStream<P, T> {
    /// Creates a new chunked HTTP/1.1 stream decoder (`vlc_chunked_open`).
    pub fn new(parent: P, tls: T) -> Self {
        Self {
            parent: Some(parent),
            tls,
            chunk_length: 0,
            eof: false,
            error: false,
        }
    }

    /// Returns `true` if the terminating zero-length chunk has been seen.
    pub const fn is_eof(&self) -> bool {
        self.eof
    }

    /// Returns `true` if the stream has entered a fatal protocol/I/O error state.
    pub const fn is_error(&self) -> bool {
        self.error
    }

    /// Returns the remaining unread bytes in the current chunk.
    pub const fn chunk_length(&self) -> u64 {
        self.chunk_length
    }

    /// Returns a shared reference to the parent stream if not yet closed.
    pub const fn parent(&self) -> Option<&P> {
        self.parent.as_ref()
    }

    /// Returns a shared reference to the underlying TLS transport.
    pub const fn tls(&self) -> &T {
        &self.tls
    }

    /// Returns a mutable reference to the underlying TLS transport.
    pub fn tls_mut(&mut self) -> &mut T {
        &mut self.tls
    }

    fn fatal(&mut self, reason: &str) -> VlcError {
        self.error = true;
        VlcError::Io(reason.to_string())
    }
}

impl<P: VlcHttpStream, T: VlcTls> VlcChunkedStream<P, T> {
    /// Reads headers/trailers (`vlc_chunked_wait`).
    ///
    /// Request trailers are not supported so far; there cannot be headers during
    /// chunked encoding, so this always returns `Ok(None)`.
    pub fn wait(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        Ok(None)
    }

    /// Reads the next chunked data block (`vlc_chunked_read`).
    pub fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.eof {
            return Ok(None);
        }
        if self.error {
            return Err(VlcError::Io(
                "HTTP chunked stream is in fatal error state".to_string(),
            ));
        }

        // Read chunk size (hexadecimal length)
        if self.chunk_length == 0 {
            // NOTE: This accepts LF in addition to CRLF. No big deal.
            let line = match self.tls.get_line() {
                Ok(Some(line)) => line,
                Ok(None) => {
                    return Err(self.fatal("protocol error: unexpected EOF reading chunk size"));
                }
                Err(err) => {
                    return Err(self.fatal(&format!("protocol error reading chunk size: {err}")));
                }
            };

            self.chunk_length = match parse_chunk_size(&line) {
                Ok(len) => len,
                Err(err) => {
                    return Err(self.fatal(&format!("protocol error: {err}")));
                }
            };
        }

        // Read chunk data
        let mut block: Option<VlcFrame> = None;
        if self.chunk_length > 0 {
            let size = usize::try_from(self.chunk_length.min(VLC_CHUNKED_READ_SIZE as u64))
                .unwrap_or(VLC_CHUNKED_READ_SIZE);
            let mut buf = vec![0u8; size];

            let val = match self.tls.read(&mut buf, false) {
                Ok(n) if n > 0 => n.min(size),
                Ok(_) => {
                    return Err(self.fatal("unexpected end of connection during chunk payload"));
                }
                Err(err) => {
                    return Err(self.fatal(&format!("connection error during chunk payload: {err}")));
                }
            };

            buf.truncate(val);
            self.chunk_length -= val as u64;
            block = Some(VlcFrame::new(buf));
        } else {
            self.eof = true;
        }

        // Read chunk end (CRLF)
        if self.chunk_length == 0 {
            let mut crlf = [0u8; 2];
            match self.tls.read(&mut crlf, true) {
                Ok(n) if n == 2 && &crlf == b"\r\n" => {}
                _ => {
                    self.fatal("missing or invalid CRLF after chunk");
                }
            }
        }

        Ok(block)
    }

    /// Closes the chunked stream and its parent stream (`vlc_chunked_close`).
    pub fn close_stream(&mut self, abort: bool) {
        if !self.eof {
            // Abort connection if stream is closed before end
            self.error = true;
        }

        if let Some(mut parent) = self.parent.take() {
            parent.close(abort || self.error);
        }
    }
}

impl<P: VlcHttpStream, T: VlcTls> VlcHttpStream for VlcChunkedStream<P, T> {
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        self.wait()
    }

    fn write(&mut self, _data: &[u8], _eos: bool) -> VlcResult<usize> {
        Err(VlcError::Unsupported(
            "chunked read stream does not support write".to_string(),
        ))
    }

    fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        self.read_block()
    }

    fn close(&mut self, abort: bool) {
        self.close_stream(abort);
    }
}

/// Opens an HTTP/1.1 chunked decoding stream (`vlc_chunked_open`).
pub fn vlc_chunked_open<P: VlcHttpStream, T: VlcTls>(
    parent: P,
    tls: T,
) -> VlcChunkedStream<P, T> {
    VlcChunkedStream::new(parent, tls)
}

/// Waits for headers/trailers on a chunked stream (`vlc_chunked_wait`).
pub fn vlc_chunked_wait<P: VlcHttpStream, T: VlcTls>(
    stream: &mut VlcChunkedStream<P, T>,
) -> Option<VlcHttpMsg> {
    stream.wait().ok().flatten()
}

/// Reads the next data block from a chunked stream (`vlc_chunked_read`).
pub fn vlc_chunked_read<P: VlcHttpStream, T: VlcTls>(
    stream: &mut VlcChunkedStream<P, T>,
) -> VlcResult<Option<VlcFrame>> {
    stream.read_block()
}

/// Closes a chunked stream (`vlc_chunked_close`).
pub fn vlc_chunked_close<P: VlcHttpStream, T: VlcTls>(
    mut stream: VlcChunkedStream<P, T>,
    abort: bool,
) {
    stream.close_stream(abort);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockTls {
        rx: VecDeque<u8>,
        tx: Vec<u8>,
        max_read_chunk: Option<usize>,
        max_write_chunk: Option<usize>,
    }

    impl MockTls {
        fn with_input(data: &[u8]) -> Self {
            Self {
                rx: data.iter().copied().collect(),
                ..Self::default()
            }
        }
    }

    impl VlcTls for MockTls {
        fn read(&mut self, buf: &mut [u8], waitall: bool) -> VlcResult<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            let limit = if waitall {
                buf.len()
            } else {
                self.max_read_chunk.unwrap_or(buf.len()).min(buf.len())
            };
            let mut n = 0;
            while n < limit {
                match self.rx.pop_front() {
                    Some(b) => {
                        buf[n] = b;
                        n += 1;
                    }
                    None => break,
                }
            }
            Ok(n)
        }

        fn write(&mut self, buf: &[u8]) -> VlcResult<usize> {
            let n = self.max_write_chunk.unwrap_or(buf.len()).min(buf.len());
            self.tx.extend_from_slice(&buf[..n]);
            Ok(n)
        }
    }

    #[derive(Clone, Default)]
    struct MockParent {
        closed_with_abort: Rc<RefCell<Option<bool>>>,
    }

    impl VlcHttpStream for MockParent {
        fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
            Ok(None)
        }

        fn write(&mut self, _data: &[u8], _eos: bool) -> VlcResult<usize> {
            Err(VlcError::Unsupported("mock parent".to_string()))
        }

        fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
            Ok(None)
        }

        fn close(&mut self, abort: bool) {
            *self.closed_with_abort.borrow_mut() = Some(abort);
        }
    }

    #[test]
    fn test_vlc_https_chunked_write_encoding() {
        let mut tls = MockTls::default();
        assert_eq!(vlc_https_chunked_write(&mut tls, b"", false), Ok(0));
        assert!(tls.tx.is_empty());

        assert_eq!(vlc_https_chunked_write(&mut tls, b"Hello", false), Ok(5));
        assert_eq!(vlc_https_chunked_write(&mut tls, b"World!", true), Ok(6));
        assert_eq!(&tls.tx, b"5\r\nHello\r\n6\r\nWorld!\r\n0\r\n\r\n");

        let mut short_tls = MockTls {
            max_write_chunk: Some(2),
            ..MockTls::default()
        };
        assert!(vlc_https_chunked_write(&mut short_tls, b"Hello", true).is_err());
    }

    #[test]
    fn test_parse_chunk_size_and_extensions() {
        assert_eq!(parse_chunk_size("0"), Ok(0));
        assert_eq!(parse_chunk_size("1f"), Ok(31));
        assert_eq!(parse_chunk_size("600;name=val;other=1"), Ok(1536));
        assert!(parse_chunk_size("").is_err());
        assert!(parse_chunk_size(";ext").is_err());
        assert!(parse_chunk_size("5 ").is_err());
        assert!(parse_chunk_size("0x5").is_err());
        assert!(parse_chunk_size("ffffffffffffffff").is_err());
        assert!(parse_chunk_size("10000000000000000").is_err());
    }

    #[test]
    fn test_chunked_stream_large_and_multi_chunk_roundtrip() {
        let payload1: Vec<u8> = (0..2000).map(|i| (i % 251) as u8).collect();
        let payload2 = b"tail-bytes";

        let mut writer = MockTls::default();
        vlc_https_chunked_write(&mut writer, &payload1, false).unwrap();
        vlc_https_chunked_write(&mut writer, payload2, true).unwrap();

        let parent = MockParent::default();
        let tls = MockTls::with_input(&writer.tx);
        let mut stream = vlc_chunked_open(parent.clone(), tls);

        assert_eq!(vlc_chunked_wait(&mut stream), None);
        assert!(matches!(stream.write(b"x", false), Err(VlcError::Unsupported(_))));

        let mut decoded = Vec::new();
        while let Some(frame) = vlc_chunked_read(&mut stream).unwrap() {
            assert!(frame.data.len() <= VLC_CHUNKED_READ_SIZE);
            decoded.extend_from_slice(&frame.data);
        }

        let mut expected = payload1;
        expected.extend_from_slice(payload2);
        assert_eq!(decoded, expected);
        assert!(stream.is_eof());
        assert!(!stream.is_error());
        assert_eq!(vlc_chunked_read(&mut stream), Ok(None));

        vlc_chunked_close(stream, false);
        assert_eq!(*parent.closed_with_abort.borrow(), Some(false));
    }

    #[test]
    fn test_chunked_stream_early_close_aborts_parent() {
        let mut writer = MockTls::default();
        vlc_https_chunked_write(&mut writer, b"incomplete", true).unwrap();

        let parent = MockParent::default();
        let mut stream = vlc_chunked_open(parent.clone(), MockTls::with_input(&writer.tx));
        let frame = vlc_chunked_read(&mut stream).unwrap().unwrap();
        assert_eq!(frame.data, b"incomplete");
        assert!(!stream.is_eof());

        vlc_chunked_close(stream, false);
        assert_eq!(*parent.closed_with_abort.borrow(), Some(true));
    }

    #[test]
    fn test_chunked_stream_bad_crlf_and_protocol_errors() {
        // Invalid chunk size line
        let parent1 = MockParent::default();
        let mut bad_size = vlc_chunked_open(parent1.clone(), MockTls::with_input(b"not-hex\r\n"));
        assert!(vlc_chunked_read(&mut bad_size).is_err());
        assert!(bad_size.is_error());
        assert!(vlc_chunked_read(&mut bad_size).is_err());
        vlc_chunked_close(bad_size, false);
        assert_eq!(*parent1.closed_with_abort.borrow(), Some(true));

        // Bad CRLF after chunk payload: block is still returned, error is latched
        let parent2 = MockParent::default();
        let mut bad_crlf = vlc_chunked_open(
            parent2.clone(),
            MockTls::with_input(b"3;ext=1\r\nabcXX0\r\n\r\n"),
        );
        let frame = vlc_chunked_read(&mut bad_crlf).unwrap().unwrap();
        assert_eq!(frame.data, b"abc");
        assert!(bad_crlf.is_error());
        assert!(vlc_chunked_read(&mut bad_crlf).is_err());
        vlc_chunked_close(bad_crlf, false);
        assert_eq!(*parent2.closed_with_abort.borrow(), Some(true));
    }
}
