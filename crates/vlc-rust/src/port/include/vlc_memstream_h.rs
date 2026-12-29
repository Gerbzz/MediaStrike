//! Pure-Rust port of `videolan/vlc` `include/vlc_memstream.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_memstream.h`
//! - Copyright (C) 2016 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In-memory formatted output byte stream (`vlc_memstream`), analogous to POSIX
//! `open_memstream()`. Writes are buffered until `flush()` or `close()`, which
//! synchronize `ptr` and `length` for inspection or ownership transfer.

use std::fmt;
use std::io;

use crate::prelude::*;

/// C `<stdio.h>` end-of-file / error sentinel returned by C-compatible helpers.
pub const EOF: i32 = -1;

/// In-memory byte stream object (`struct vlc_memstream`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMemstream {
    /// Synchronized output buffer (updated on `flush` and `close`).
    pub ptr: Vec<u8>,
    /// Synchronized byte length of `ptr`.
    pub length: usize,
    pending: Vec<u8>,
    open: bool,
    error: bool,
}

/// C-style type alias for `VlcMemstream`.
#[allow(non_camel_case_types)]
pub type vlc_memstream = VlcMemstream;

impl VlcMemstream {
    /// Creates and initializes a new open in-memory byte stream.
    pub fn open() -> Self {
        let mut ms = Self::default();
        ms.reset_open();
        ms
    }

    /// Initializes or resets this byte stream object into an open state.
    pub fn reset_open(&mut self) {
        self.ptr.clear();
        self.length = 0;
        self.pending.clear();
        self.open = true;
        self.error = false;
    }

    /// Returns `true` if the stream is currently open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Returns `true` if an error has occurred on this stream.
    pub fn has_error(&self) -> bool {
        self.error
    }

    /// Returns the synchronized byte length (`self.length`).
    pub fn len(&self) -> usize {
        self.length
    }

    /// Returns `true` if the synchronized buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Returns the synchronized buffer slice (populated on `flush` and `close`).
    pub fn as_bytes(&self) -> &[u8] {
        &self.ptr
    }

    /// Returns the unflushed staging buffer slice.
    pub fn pending_bytes(&self) -> &[u8] {
        &self.pending
    }

    /// Interprets the synchronized buffer as UTF-8.
    pub fn as_str(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.ptr)
    }

    /// Flushes any pending writes into `self.ptr` and updates `self.length`.
    pub fn flush(&mut self) -> VlcResult<()> {
        if !self.open {
            return Err(VlcError::Io("memstream is not open".to_owned()));
        }
        if self.error {
            return Err(VlcError::Io("memstream is in an error state".to_owned()));
        }
        self.ptr.append(&mut self.pending);
        self.length = self.ptr.len();
        Ok(())
    }

    /// Flushes pending writes and closes the stream, preserving `self.ptr`.
    pub fn close(&mut self) -> VlcResult<()> {
        if !self.open {
            return Err(VlcError::Io("memstream is already closed".to_owned()));
        }
        self.open = false;
        if self.error {
            self.pending.clear();
            self.ptr.clear();
            self.length = 0;
            return Err(VlcError::Io("memstream encountered a write error".to_owned()));
        }
        self.ptr.append(&mut self.pending);
        self.length = self.ptr.len();
        Ok(())
    }

    /// Appends a binary slice to the stream, returning the number of bytes written.
    pub fn write_bytes(&mut self, data: &[u8]) -> usize {
        if !self.open || self.error {
            return 0;
        }
        self.pending.extend_from_slice(data);
        data.len()
    }

    /// Appends a single byte to the stream.
    pub fn put_byte(&mut self, byte: u8) -> VlcResult<()> {
        if !self.open || self.error {
            return Err(VlcError::Io("memstream is closed or in error state".to_owned()));
        }
        self.pending.push(byte);
        Ok(())
    }

    /// Appends a string slice to the stream, returning the number of bytes written.
    pub fn put_str(&mut self, s: &str) -> VlcResult<usize> {
        if !self.open || self.error {
            return Err(VlcError::Io("memstream is closed or in error state".to_owned()));
        }
        self.pending.extend_from_slice(s.as_bytes());
        Ok(s.len())
    }

    /// Appends formatted arguments to the stream, returning the bytes written.
    pub fn write_fmt_args(&mut self, args: fmt::Arguments<'_>) -> VlcResult<usize> {
        if !self.open || self.error {
            return Err(VlcError::Io("memstream is closed or in error state".to_owned()));
        }
        let start = self.pending.len();
        if fmt::write(self, args).is_err() {
            self.error = true;
            return Err(VlcError::Io("memstream formatting failed".to_owned()));
        }
        Ok(self.pending.len().saturating_sub(start))
    }

    /// Takes ownership of the synchronized buffer, leaving an empty buffer behind.
    pub fn take_bytes(&mut self) -> Vec<u8> {
        self.length = 0;
        std::mem::take(&mut self.ptr)
    }

    /// Closes the stream if still open and returns the accumulated byte buffer.
    pub fn into_bytes(mut self) -> VlcResult<Vec<u8>> {
        if self.open {
            self.close()?;
        } else if self.error {
            return Err(VlcError::Io("memstream encountered an error".to_owned()));
        }
        Ok(self.ptr)
    }

    /// Closes the stream if still open and returns the accumulated UTF-8 string.
    pub fn into_string(self) -> VlcResult<String> {
        let bytes = self.into_bytes()?;
        String::from_utf8(bytes).map_err(|e| VlcError::InvalidArg(e.to_string()))
    }
}

impl io::Write for VlcMemstream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !self.open || self.error {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "memstream is closed or in error state",
            ));
        }
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        VlcMemstream::flush(self).map_err(|e| io::Error::new(io::ErrorKind::BrokenPipe, e.to_string()))
    }
}

impl fmt::Write for VlcMemstream {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if !self.open || self.error {
            return Err(fmt::Error);
        }
        self.pending.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

/// Initializes a byte stream object (`vlc_memstream_open`).
///
/// Returns `0` on success.
pub fn vlc_memstream_open(ms: &mut VlcMemstream) -> i32 {
    ms.reset_open();
    0
}

/// Flushes a byte stream object so `ms.ptr` and `ms.length` are synchronized.
///
/// Returns `0` on success or `EOF` (`-1`) on failure.
pub fn vlc_memstream_flush(ms: &mut VlcMemstream) -> i32 {
    if ms.flush().is_ok() { 0 } else { EOF }
}

/// Flushes and closes a byte stream object while retaining `ms.ptr`.
///
/// Returns `0` on success or `EOF` (`-1`) on failure.
pub fn vlc_memstream_close(ms: &mut VlcMemstream) -> i32 {
    if ms.close().is_ok() { 0 } else { EOF }
}

/// Appends a binary blob to a byte stream (`vlc_memstream_write`).
pub fn vlc_memstream_write(ms: &mut VlcMemstream, data: &[u8]) -> usize {
    ms.write_bytes(data)
}

/// Appends a single byte (`(c & 0xff) as u8`) to a byte stream (`vlc_memstream_putc`).
///
/// Returns the written unsigned byte value (`0..=255`) or `EOF` on failure.
pub fn vlc_memstream_putc(ms: &mut VlcMemstream, c: i32) -> i32 {
    let byte = (c & 0xff) as u8;
    if ms.put_byte(byte).is_ok() {
        i32::from(byte)
    } else {
        EOF
    }
}

/// Appends a string to a byte stream (`vlc_memstream_puts`).
///
/// Returns a non-negative byte count on success or `EOF` on failure.
pub fn vlc_memstream_puts(ms: &mut VlcMemstream, s: &str) -> i32 {
    match ms.put_str(s) {
        Ok(len) => i32::try_from(len).unwrap_or(i32::MAX),
        Err(_) => EOF,
    }
}

/// Appends exactly `len` bytes from `s` to a byte stream (`vlc_memstream_puts_len`).
///
/// Returns `len` as `i32` on success, or sets the error flag and returns `EOF`
/// if the stream is not writable, `len > s.len()`, or `len` overflows `i32`.
pub fn vlc_memstream_puts_len(ms: &mut VlcMemstream, s: &str, len: usize) -> i32 {
    if !ms.open || ms.error {
        return EOF;
    }
    let bytes = s.as_bytes();
    let Some(slice) = bytes.get(..len) else {
        ms.error = true;
        return EOF;
    };
    if vlc_memstream_write(ms, slice) != len {
        ms.error = true;
        return EOF;
    }
    match i32::try_from(len) {
        Ok(n) => n,
        Err(_) => {
            ms.error = true;
            EOF
        }
    }
}

/// Appends formatted arguments to a byte stream (`vlc_memstream_vprintf`).
///
/// Returns the number of bytes written or `EOF` on failure.
pub fn vlc_memstream_vprintf(ms: &mut VlcMemstream, args: fmt::Arguments<'_>) -> i32 {
    match ms.write_fmt_args(args) {
        Ok(len) => match i32::try_from(len) {
            Ok(n) => n,
            Err(_) => {
                ms.error = true;
                EOF
            }
        },
        Err(_) => EOF,
    }
}

/// Appends formatted arguments to a byte stream (`vlc_memstream_printf`).
///
/// Returns the number of bytes written or `EOF` on failure.
pub fn vlc_memstream_printf(ms: &mut VlcMemstream, args: fmt::Arguments<'_>) -> i32 {
    vlc_memstream_vprintf(ms, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_write_flush_close_lifecycle() {
        let mut ms = VlcMemstream::default();
        assert_eq!(vlc_memstream_open(&mut ms), 0);
        assert!(ms.is_open());

        assert_eq!(vlc_memstream_puts(&mut ms, "hello"), 5);
        assert_eq!(vlc_memstream_putc(&mut ms, i32::from(b' ')), i32::from(b' '));
        assert!(ms.is_empty());

        assert_eq!(vlc_memstream_flush(&mut ms), 0);
        assert_eq!(ms.as_bytes(), b"hello ");
        assert_eq!(ms.length, 6);

        assert_eq!(vlc_memstream_write(&mut ms, b"vlc"), 3);
        assert_eq!(vlc_memstream_close(&mut ms), 0);
        assert!(!ms.is_open());
        assert_eq!(ms.as_str().unwrap(), "hello vlc");
        assert_eq!(ms.len(), 9);

        // Writes after close are rejected cleanly.
        assert_eq!(vlc_memstream_putc(&mut ms, i32::from(b'!')), EOF);
        assert_eq!(vlc_memstream_write(&mut ms, b"more"), 0);
    }

    #[test]
    fn test_printf_and_puts_len() {
        let mut ms = VlcMemstream::open();
        let n = vlc_memstream_printf(&mut ms, format_args!("{}={}", "fps", 60));
        assert_eq!(n, 6);
        assert_eq!(vlc_memstream_puts_len(&mut ms, "abcdef", 3), 3);
        assert_eq!(vlc_memstream_close(&mut ms), 0);
        assert_eq!(ms.as_str().unwrap(), "fps=60abc");

        // Requesting more bytes than available flags an error and fails close.
        let mut bad = VlcMemstream::open();
        assert_eq!(vlc_memstream_puts_len(&mut bad, "hi", 5), EOF);
        assert!(bad.has_error());
        assert_eq!(vlc_memstream_flush(&mut bad), EOF);
        assert_eq!(vlc_memstream_close(&mut bad), EOF);
        assert!(bad.is_empty());
    }

    #[test]
    fn test_io_and_fmt_write_traits() {
        let mut ms = VlcMemstream::open();
        io::Write::write_all(&mut ms, b"track:").unwrap();
        io::Write::flush(&mut ms).unwrap();
        assert_eq!(ms.as_bytes(), b"track:");

        fmt::Write::write_fmt(&mut ms, format_args!("{:02}", 7)).unwrap();
        let out = ms.into_string().unwrap();
        assert_eq!(out, "track:07");
    }

    #[test]
    fn test_unopened_double_close_and_reuse() {
        let mut ms = VlcMemstream::default();
        assert!(!ms.is_open());
        assert_eq!(vlc_memstream_puts(&mut ms, "nope"), EOF);
        assert_eq!(vlc_memstream_flush(&mut ms), EOF);
        assert_eq!(vlc_memstream_close(&mut ms), EOF);

        assert_eq!(vlc_memstream_open(&mut ms), 0);
        assert_eq!(vlc_memstream_puts(&mut ms, "ok"), 2);
        assert_eq!(vlc_memstream_close(&mut ms), 0);
        assert_eq!(vlc_memstream_close(&mut ms), EOF);
        assert_eq!(ms.take_bytes(), b"ok");
        assert!(ms.is_empty());
    }
}
