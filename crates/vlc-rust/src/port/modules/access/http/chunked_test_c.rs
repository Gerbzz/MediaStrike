//! Pure-Rust port of `videolan/vlc` `modules/access/http/chunked_test.c`.
//!
//! HTTP/1.1 chunked transfer-encoding decoder test harness and test suite.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` `modules/access/http/chunked_test.c`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cmp::min;

use crate::prelude::{VlcError, VlcFrame, VlcResult};

/// Module identifier mirroring `const char vlc_module_name[] = "test_h1chunked"`.
pub const VLC_MODULE_NAME: &str = "test_h1chunked";

/// Maximum chunk payload size read per `ChunkedHttpStream::read` call,
/// matching `chunked.c`'s 1536-byte read buffer.
const CHUNK_READ_SIZE: usize = 1536;

/// Trait mirroring `struct vlc_tls_operations` (`get_fd`, `readv`, `close`).
pub trait VlcTlsOps {
    /// Returns the underlying file descriptor, or `-1` if unavailable (`fd_callback`).
    fn get_fd(&self) -> i32;

    /// Scatter-gather read into `iov` slices (`recv_callback`).
    fn readv(&mut self, iov: &mut [&mut [u8]]) -> isize;

    /// Closes the TLS stream (`close_callback`).
    fn close(&mut self);
}

/// In-memory mock TLS stream backing `chunked_test.c`'s `stream_content`,
/// `stream_length`, and `chunked_tls`.
#[derive(Debug, Clone)]
pub struct MockTlsStream<'a> {
    content: &'a [u8],
    closed: bool,
}

impl<'a> MockTlsStream<'a> {
    /// Creates a new mock TLS stream over the provided byte slice.
    pub fn new(content: &'a [u8]) -> Self {
        Self {
            content,
            closed: false,
        }
    }

    /// Returns the number of unread bytes remaining in the stream.
    pub fn remaining(&self) -> usize {
        self.content.len()
    }

    /// Returns whether `close` has been invoked on this stream.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Reads a single byte, returning `None` on EOF.
    fn read_byte(&mut self) -> Option<u8> {
        let mut buf = [0u8; 1];
        let mut slices: [&mut [u8]; 1] = [&mut buf];
        let n = self.readv(&mut slices);
        if n == 1 { Some(buf[0]) } else { None }
    }

    /// Reads a CRLF- or LF-terminated line, stripping the line ending (`vlc_tls_GetLine`).
    /// Returns `None` if EOF is reached before a newline.
    pub fn get_line(&mut self) -> Option<String> {
        let mut line = Vec::new();
        loop {
            let b = self.read_byte()?;
            if b == b'\n' {
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                return String::from_utf8(line).ok();
            }
            line.push(b);
        }
    }

    /// Reads up to `buf.len()` bytes (`vlc_tls_Read` with `waitall = false`).
    pub fn read_some(&mut self, buf: &mut [u8]) -> isize {
        let mut slices: [&mut [u8]; 1] = [buf];
        self.readv(&mut slices)
    }

    /// Reads until `buf` is filled or EOF is reached (`vlc_tls_Read` with `waitall = true`).
    pub fn read_exact_bytes(&mut self, buf: &mut [u8]) -> usize {
        let mut total = 0;
        while total < buf.len() {
            let n = self.read_some(&mut buf[total..]);
            if n <= 0 {
                break;
            }
            total += n as usize;
        }
        total
    }
}

impl VlcTlsOps for MockTlsStream<'_> {
    fn get_fd(&self) -> i32 {
        -1
    }

    fn readv(&mut self, iov: &mut [&mut [u8]]) -> isize {
        let mut rcvd = 0usize;
        for slice in iov.iter_mut() {
            let copy = min(slice.len(), self.content.len());
            if copy > 0 {
                slice[..copy].copy_from_slice(&self.content[..copy]);
                self.content = &self.content[copy..];
                rcvd += copy;
            }
        }
        rcvd as isize
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Trait mirroring `struct vlc_http_stream_cbs` for the parent stream close hook.
pub trait HttpStreamParent {
    /// Invoked when the child chunked stream closes (`stream_close_callback`).
    fn on_close(&mut self, bad: bool);
}

/// Mock parent HTTP stream verifying `bad == stream_bad` on close.
#[derive(Debug, Clone)]
pub struct MockChunkedParent {
    expected_bad: bool,
    observed_bad: Option<bool>,
}

impl MockChunkedParent {
    /// Creates a parent stream expecting `bad == expected_bad` upon close.
    pub fn new(expected_bad: bool) -> Self {
        Self {
            expected_bad,
            observed_bad: None,
        }
    }

    /// Returns the `bad` flag passed to `on_close`, if already closed.
    pub fn observed_bad(&self) -> Option<bool> {
        self.observed_bad
    }
}

impl HttpStreamParent for MockChunkedParent {
    fn on_close(&mut self, bad: bool) {
        assert_eq!(
            bad, self.expected_bad,
            "stream_close_callback: expected bad={}, got bad={}",
            self.expected_bad, bad
        );
        self.observed_bad = Some(bad);
    }
}

/// Pure-Rust HTTP/1.1 chunked transfer-encoding stream decoder (`vlc_chunked_stream`).
#[derive(Debug)]
pub struct ChunkedHttpStream<'a, P: HttpStreamParent = MockChunkedParent> {
    parent: P,
    tls: MockTlsStream<'a>,
    chunk_length: u64,
    eof: bool,
    error: bool,
}

impl<'a, P: HttpStreamParent> ChunkedHttpStream<'a, P> {
    /// Opens a chunked HTTP stream wrapping `parent` and `tls` (`vlc_chunked_open`).
    pub fn open(parent: P, tls: MockTlsStream<'a>) -> Self {
        Self {
            parent,
            tls,
            chunk_length: 0,
            eof: false,
            error: false,
        }
    }

    /// Reads headers from a chunked stream (`vlc_chunked_wait` / `vlc_http_stream_read_headers`).
    /// Always returns `None` because chunked transfer encoding carries no separate header block.
    pub fn read_headers(&mut self) -> Option<()> {
        None
    }

    /// Reads the next chunk payload frame (`vlc_chunked_read` / `vlc_http_stream_read`).
    ///
    /// - `Ok(Some(frame))`: decoded chunk data slice.
    /// - `Ok(None)`: end of stream (`NULL` in C).
    /// - `Err(VlcError::Io(_))`: protocol or I/O error (`vlc_http_error` in C).
    pub fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.eof {
            return Ok(None);
        }
        if self.error {
            return Err(VlcError::Io("chunked stream in error state".to_string()));
        }

        // Read chunk size (hexadecimal length, optional `;` chunk extension).
        if self.chunk_length == 0 {
            let line = match self.tls.get_line() {
                Some(line) => line,
                None => return self.fatal("unexpected EOF reading chunk size"),
            };

            match parse_chunk_size(&line) {
                Some(len) if len != u64::MAX => self.chunk_length = len,
                _ => return self.fatal("invalid HTTP chunk size"),
            }
        }

        // Read chunk data or mark EOF on the terminal zero-length chunk.
        let mut frame: Option<VlcFrame> = None;
        if self.chunk_length > 0 {
            let size = min(CHUNK_READ_SIZE as u64, self.chunk_length) as usize;
            let mut buf = vec![0u8; size];
            let n = self.tls.read_some(&mut buf);
            if n <= 0 {
                return self.fatal("unexpected EOF or error reading chunk payload");
            }
            let n = n as usize;
            buf.truncate(n);
            self.chunk_length -= n as u64;
            frame = Some(VlcFrame::new(buf));
        } else {
            self.eof = true;
        }

        // Read chunk trailing CRLF once the current chunk is exhausted.
        if self.chunk_length == 0 {
            let mut crlf = [0u8; 2];
            if self.tls.read_exact_bytes(&mut crlf) < 2 || crlf != *b"\r\n" {
                self.error = true;
            }
        }

        Ok(frame)
    }

    /// Closes the chunked stream and notifies the parent (`vlc_chunked_close`).
    pub fn close(mut self, abort: bool) -> P {
        if !self.eof {
            self.error = true;
        }
        self.tls.close();
        self.parent.on_close(abort || self.error);
        self.parent
    }

    fn fatal(&mut self, reason: &str) -> VlcResult<Option<VlcFrame>> {
        self.error = true;
        Err(VlcError::Io(reason.to_string()))
    }
}

/// Parses an HTTP/1.1 chunk-size line matching `sscanf(line, "%" SCNxMAX "%tn", ...)`.
/// Accepts optional leading ASCII whitespace, 1+ hex digits, followed by end-of-line or `;`.
fn parse_chunk_size(line: &str) -> Option<u64> {
    let trimmed = line.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let hex_len = trimmed
        .bytes()
        .take_while(|b| b.is_ascii_hexdigit())
        .count();
    if hex_len == 0 {
        return None;
    }

    let (hex_part, rest) = trimmed.split_at(hex_len);
    if !rest.is_empty() && !rest.starts_with(';') {
        return None;
    }

    u64::from_str_radix(hex_part, 16).ok()
}

/// Opens a chunked HTTP stream (`vlc_chunked_open`).
pub fn vlc_chunked_open<'a, P: HttpStreamParent>(
    parent: P,
    tls: MockTlsStream<'a>,
) -> ChunkedHttpStream<'a, P> {
    ChunkedHttpStream::open(parent, tls)
}

/// Ports `test_good()` from `chunked_test.c`.
pub fn test_good() {
    let payload = b"A\r\n1234567890\r\n1A; ext-foo=1\r\nabcdefghijklmnopqrstuvwxyz\r\n0\r\n\r\n";
    let parent = MockChunkedParent::new(false);
    let tls = MockTlsStream::new(payload);

    let mut s = vlc_chunked_open(parent, tls);
    assert!(s.read_headers().is_none());

    let b = s.read().expect("first chunk read should not error");
    let b = b.expect("first chunk should be present");
    assert_eq!(b.data.len(), 10);
    assert_eq!(b.data.as_slice(), b"1234567890");

    let b = s.read().expect("second chunk read should not error");
    let b = b.expect("second chunk should be present");
    assert_eq!(b.data.len(), 26);
    assert_eq!(b.data.as_slice(), b"abcdefghijklmnopqrstuvwxyz");

    assert_eq!(s.read().expect("EOF read 1 should not error"), None);
    assert_eq!(s.read().expect("EOF read 2 should not error"), None);

    let parent = s.close(false);
    assert_eq!(parent.observed_bad(), Some(false));
}

/// Ports `test_empty()` from `chunked_test.c`.
pub fn test_empty() {
    let payload = b"0\r\n";
    let parent = MockChunkedParent::new(true);
    let tls = MockTlsStream::new(payload);

    let mut s = vlc_chunked_open(parent, tls);
    assert_eq!(s.read().expect("empty terminal chunk returns None"), None);
    assert_eq!(s.read().expect("subsequent EOF read returns None"), None);

    let parent = s.close(false);
    assert_eq!(parent.observed_bad(), Some(true));
}

/// Ports `test_bad(const char *payload)` from `chunked_test.c`.
pub fn test_bad(payload: &[u8]) {
    let parent = MockChunkedParent::new(true);
    let tls = MockTlsStream::new(payload);

    let mut s = vlc_chunked_open(parent, tls);
    loop {
        match s.read() {
            Err(_) => break,
            Ok(Some(b)) => {
                assert!(!b.data.is_empty());
            }
            Ok(None) => panic!("unexpected clean EOF in test_bad"),
        }
    }

    let parent = s.close(false);
    assert_eq!(parent.observed_bad(), Some(true));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_good_chunked_stream() {
        test_good();
    }

    #[test]
    fn test_empty_chunked_stream_missing_trailer() {
        test_empty();
    }

    #[test]
    fn test_bad_chunked_streams() {
        test_bad(b"");
        test_bad(b"A\r\n123456789");
        test_bad(b"Z\r\n123456789");
    }

    #[test]
    fn test_tls_callbacks_and_chunk_size_parser() {
        let mut tls = MockTlsStream::new(b"abcdef");
        assert_eq!(tls.get_fd(), -1);
        assert_eq!(tls.remaining(), 6);

        let mut p1 = [0u8; 2];
        let mut p2 = [0u8; 4];
        let mut iov: [&mut [u8]; 2] = [&mut p1, &mut p2];
        assert_eq!(tls.readv(&mut iov), 6);
        assert_eq!(&p1, b"ab");
        assert_eq!(&p2, b"cdef");
        assert_eq!(tls.remaining(), 0);

        tls.close();
        assert!(tls.is_closed());

        assert_eq!(parse_chunk_size("A"), Some(10));
        assert_eq!(parse_chunk_size("1A; ext-foo=1"), Some(26));
        assert_eq!(parse_chunk_size("0"), Some(0));
        assert_eq!(parse_chunk_size("Z"), None);
        assert_eq!(parse_chunk_size("1A trailing"), None);
    }
}
