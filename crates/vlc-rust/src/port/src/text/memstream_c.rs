//! Pure-Rust port of `videolan/vlc` `src/text/memstream.c` (and `include/vlc_memstream.h`).
//!
//! Original upstream file: `src/text/memstream.c` (~226 LOC)
//! Copyright (C) 2016 Rémi Denis-Courmont
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GPL-2.0-or-later.
//!
//! Provides heap-backed in-memory output byte streams (`VlcMemstream` / `vlc_memstream`)
//! mirroring POSIX `open_memstream()` and VLC's portable fallback implementation in
//! 100% safe Rust.

use std::fmt;
use std::io;

use crate::prelude::*;

/// Standard C `EOF` return value (`-1`) used by `vlc_memstream_*` functions on failure.
pub const EOF: i32 = -1;

/// C-compatible type alias for [`VlcMemstream`].
pub type vlc_memstream = VlcMemstream;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum StreamState {
    /// Uninitialized or closed (`stream == NULL` in C).
    Closed,
    /// Open and writable (`stream != NULL && !ferror(stream)` in C).
    Open,
    /// Sticky failure state (`ferror(stream)` or `length == SIZE_MAX` in C).
    Error,
}

/// Heap-backed in-memory output byte stream (`struct vlc_memstream`).
///
/// Mirrors the C lifecycle:
/// - `VlcMemstream::default()` starts closed/unopened (like a zero-initialized C struct).
/// - `VlcMemstream::new()` or [`vlc_memstream_open`] opens a fresh empty buffer.
/// - Writes append bytes and keep `length` synchronized; arithmetic overflow or
///   allocation failure places the stream into a sticky error state (`length == usize::MAX`).
/// - [`vlc_memstream_flush`] checks stream health and synchronizes the buffer.
/// - [`vlc_memstream_close`] finishes the stream, preserving the formatted buffer on
///   success or discarding it and returning [`EOF`] on error.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMemstream {
    state: StreamState,
    buffer: Option<Vec<u8>>,
    /// Byte length of the formatted buffer, or `usize::MAX` when a write/format error occurs.
    pub length: usize,
}

impl Default for VlcMemstream {
    fn default() -> Self {
        Self {
            state: StreamState::Closed,
            buffer: None,
            length: 0,
        }
    }
}

impl VlcMemstream {
    /// Creates and opens a new empty in-memory byte stream.
    pub fn new() -> Self {
        let mut ms = Self::default();
        let _ = ms.open();
        ms
    }

    /// Initializes or re-opens the byte stream object (`vlc_memstream_open`).
    ///
    /// Returns `0` on success or [`EOF`] on failure.
    pub fn open(&mut self) -> i32 {
        self.buffer = Some(Vec::new());
        self.length = 0;
        self.state = StreamState::Open;
        0
    }

    /// Flushes and validates the stream (`vlc_memstream_flush`).
    ///
    /// Returns `0` if the stream is open and error-free (meaning [`Self::as_bytes`]
    /// and [`Self::length`] are valid), or [`EOF`] otherwise.
    pub fn flush_stream(&mut self) -> i32 {
        if self.state != StreamState::Open || self.length == usize::MAX {
            return EOF;
        }
        match &self.buffer {
            Some(buf) => {
                self.length = buf.len();
                0
            }
            None => EOF,
        }
    }

    /// Closes the stream (`vlc_memstream_close`).
    ///
    /// On success, returns `0` and retains the formatted buffer for inspection via
    /// [`Self::as_bytes`], [`Self::as_str`], or extraction via [`Self::take_bytes`].
    /// If the stream was never opened, was already closed, or encountered an error,
    /// discards any buffer and returns [`EOF`].
    pub fn close(&mut self) -> i32 {
        let was_open = self.state == StreamState::Open;
        let has_error = self.state == StreamState::Error || self.length == usize::MAX;
        self.state = StreamState::Closed;

        if !was_open || has_error {
            self.buffer = None;
            self.length = 0;
            return EOF;
        }

        match &self.buffer {
            Some(buf) => {
                self.length = buf.len();
                0
            }
            None => {
                self.length = 0;
                EOF
            }
        }
    }

    /// Appends a byte slice to the stream (`vlc_memstream_write`).
    ///
    /// Returns the number of bytes written (`0` if `data` is empty, the stream is not
    /// open, or an overflow/allocation error occurs).
    pub fn write_bytes(&mut self, data: &[u8]) -> usize {
        if self.state != StreamState::Open {
            return 0;
        }
        if data.is_empty() {
            return 0;
        }
        if self.length == usize::MAX {
            self.mark_error();
            return 0;
        }

        // Mirror C `ckd_add(&newlen, ms->length, len)` + `ckd_add(&newlen, newlen, 1)`
        // (preserving room for a trailing NUL byte as in the C fallback implementation).
        let Some(_new_len) = self
            .length
            .checked_add(data.len())
            .and_then(|n| n.checked_add(1))
        else {
            self.mark_error();
            return 0;
        };

        let Some(buf) = self.buffer.as_mut() else {
            self.mark_error();
            return 0;
        };

        if buf.try_reserve(data.len()).is_err() {
            self.mark_error();
            return 0;
        }

        buf.extend_from_slice(data);
        self.length = buf.len();
        data.len()
    }

    /// Appends a single byte (`(c as u8)`) to the stream (`vlc_memstream_putc`).
    ///
    /// Returns the written byte value (`0..=255`) on success, or [`EOF`] on error.
    pub fn putc(&mut self, c: i32) -> i32 {
        if self.state != StreamState::Open {
            return EOF;
        }
        let byte = c as u8;
        if self.write_bytes(&[byte]) == 1 {
            i32::from(byte)
        } else {
            EOF
        }
    }

    /// Appends a string slice to the stream (`vlc_memstream_puts`).
    ///
    /// Returns `0` on success or [`EOF`] on error.
    pub fn puts(&mut self, s: &str) -> i32 {
        if self.state != StreamState::Open {
            return EOF;
        }
        let bytes = s.as_bytes();
        if self.write_bytes(bytes) == bytes.len() {
            0
        } else {
            EOF
        }
    }

    /// Appends a byte slice of known length to the stream (`vlc_memstream_puts_len`).
    ///
    /// Returns the written length as `i32` on success, or [`EOF`] on error or `i32` overflow.
    pub fn puts_len(&mut self, s: &[u8]) -> i32 {
        if self.state != StreamState::Open {
            return EOF;
        }
        let Ok(len_i32) = i32::try_from(s.len()) else {
            self.mark_error();
            return EOF;
        };
        if self.write_bytes(s) == s.len() {
            len_i32
        } else {
            EOF
        }
    }

    /// Formats `args` and appends them to the stream (`vlc_memstream_vprintf` / `vlc_memstream_printf`).
    ///
    /// Returns the number of bytes appended on success, or [`EOF`] on formatting/overflow error.
    pub fn write_fmt_args(&mut self, args: fmt::Arguments<'_>) -> i32 {
        if self.state != StreamState::Open {
            return EOF;
        }

        let mut formatted = String::new();
        if fmt::write(&mut formatted, args).is_err() {
            self.mark_error();
            return EOF;
        }

        let bytes = formatted.as_bytes();
        let Ok(len_i32) = i32::try_from(bytes.len()) else {
            self.mark_error();
            return EOF;
        };

        if self.write_bytes(bytes) == bytes.len() {
            len_i32
        } else {
            EOF
        }
    }

    /// Returns `true` if the stream is currently open (even if an error occurred before close).
    pub fn is_open(&self) -> bool {
        matches!(self.state, StreamState::Open | StreamState::Error)
    }

    /// Returns `true` if the stream is in a sticky error state.
    pub fn has_error(&self) -> bool {
        self.state == StreamState::Error || self.length == usize::MAX
    }

    /// Returns the current valid buffer length in bytes (`0` if uninitialized or errored).
    pub fn len(&self) -> usize {
        if self.has_error() {
            0
        } else {
            self.buffer.as_ref().map_or(0, Vec::len)
        }
    }

    /// Returns `true` if the buffer has zero bytes or no buffer is present.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns a slice view of the buffer (`ms->ptr`), if available and not in an error state.
    pub fn as_bytes(&self) -> Option<&[u8]> {
        if self.has_error() {
            None
        } else {
            self.buffer.as_deref()
        }
    }

    /// Alias for [`Self::as_bytes`], mirroring `ms->ptr` in C.
    pub fn ptr(&self) -> Option<&[u8]> {
        self.as_bytes()
    }

    /// Views the buffer as UTF-8 `&str`, if present and valid UTF-8.
    pub fn as_str(&self) -> Result<Option<&str>, std::str::Utf8Error> {
        match self.as_bytes() {
            Some(bytes) => std::str::from_utf8(bytes).map(Some),
            None => Ok(None),
        }
    }

    /// Closes the stream if open and takes ownership of the resulting byte buffer.
    pub fn take_bytes(&mut self) -> VlcResult<Vec<u8>> {
        if self.is_open() && self.close() != 0 {
            return Err(VlcError::Io("memstream close failed".to_owned()));
        }
        if self.has_error() {
            return Err(VlcError::Io("memstream is in an error state".to_owned()));
        }
        self.length = 0;
        self.buffer
            .take()
            .ok_or_else(|| VlcError::Io("memstream has no buffer".to_owned()))
    }

    /// Consumes the stream, closing it if needed, and returns the accumulated bytes.
    pub fn into_bytes(mut self) -> VlcResult<Vec<u8>> {
        self.take_bytes()
    }

    /// Consumes the stream, closing it if needed, and converts the accumulated bytes into a `String`.
    pub fn into_string(self) -> VlcResult<String> {
        let bytes = self.into_bytes()?;
        String::from_utf8(bytes)
            .map_err(|e| VlcError::InvalidArg(format!("memstream buffer is not valid UTF-8: {e}")))
    }

    fn mark_error(&mut self) {
        self.state = StreamState::Error;
        self.length = usize::MAX;
    }
}

impl io::Write for VlcMemstream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.state != StreamState::Open {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "memstream is not open",
            ));
        }
        if buf.is_empty() {
            return Ok(0);
        }
        let written = self.write_bytes(buf);
        if written == 0 {
            Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "memstream write failed",
            ))
        } else {
            Ok(written)
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.flush_stream() == 0 {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "memstream flush failed",
            ))
        }
    }
}

impl fmt::Write for VlcMemstream {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if self.puts(s) == 0 {
            Ok(())
        } else {
            Err(fmt::Error)
        }
    }
}

/// Initializes a byte stream object (`vlc_memstream_open`).
pub fn vlc_memstream_open(ms: &mut VlcMemstream) -> i32 {
    ms.open()
}

/// Flushes a byte stream object (`vlc_memstream_flush`).
pub fn vlc_memstream_flush(ms: &mut VlcMemstream) -> i32 {
    ms.flush_stream()
}

/// Closes a byte stream object (`vlc_memstream_close`).
pub fn vlc_memstream_close(ms: &mut VlcMemstream) -> i32 {
    ms.close()
}

/// Appends a binary blob to a byte stream (`vlc_memstream_write`).
pub fn vlc_memstream_write(ms: &mut VlcMemstream, ptr: &[u8]) -> usize {
    ms.write_bytes(ptr)
}

/// Appends a single byte to a byte stream (`vlc_memstream_putc`).
pub fn vlc_memstream_putc(ms: &mut VlcMemstream, c: i32) -> i32 {
    ms.putc(c)
}

/// Appends a string to a byte stream (`vlc_memstream_puts`).
pub fn vlc_memstream_puts(ms: &mut VlcMemstream, str_val: &str) -> i32 {
    ms.puts(str_val)
}

/// Appends a byte slice of known length to a byte stream (`vlc_memstream_puts_len`).
pub fn vlc_memstream_puts_len(ms: &mut VlcMemstream, str_val: &[u8]) -> i32 {
    ms.puts_len(str_val)
}

/// Appends formatted arguments to a byte stream (`vlc_memstream_vprintf`).
pub fn vlc_memstream_vprintf(ms: &mut VlcMemstream, args: fmt::Arguments<'_>) -> i32 {
    ms.write_fmt_args(args)
}

/// Appends formatted arguments to a byte stream (`vlc_memstream_printf`).
pub fn vlc_memstream_printf(ms: &mut VlcMemstream, args: fmt::Arguments<'_>) -> i32 {
    ms.write_fmt_args(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as FmtWrite;
    use std::io::Write as IoWrite;

    #[test]
    fn open_write_flush_close_round_trip() {
        let mut ms = VlcMemstream::default();
        assert_eq!(vlc_memstream_open(&mut ms), 0);
        assert!(ms.is_open());
        assert_eq!(ms.length, 0);

        assert_eq!(vlc_memstream_puts(&mut ms, "hello"), 0);
        assert_eq!(vlc_memstream_putc(&mut ms, b' ' as i32), b' ' as i32);
        assert_eq!(vlc_memstream_write(&mut ms, b"world"), 5);
        assert_eq!(vlc_memstream_puts_len(&mut ms, b"!"), 1);

        assert_eq!(vlc_memstream_flush(&mut ms), 0);
        assert_eq!(ms.length, 12);
        assert_eq!(ms.as_bytes(), Some(b"hello world!".as_slice()));

        assert_eq!(vlc_memstream_close(&mut ms), 0);
        assert!(!ms.is_open());
        assert_eq!(ms.as_str().unwrap(), Some("hello world!"));

        // Post-close operations fail cleanly just like C stream == NULL.
        assert_eq!(vlc_memstream_write(&mut ms, b"more"), 0);
        assert_eq!(vlc_memstream_flush(&mut ms), EOF);
        assert_eq!(vlc_memstream_close(&mut ms), EOF);
        assert_eq!(ms.as_bytes(), None);
    }

    #[test]
    fn printf_and_std_write_traits() {
        let mut ms = VlcMemstream::new();
        let n = vlc_memstream_printf(&mut ms, format_args!("count={}", 42));
        assert_eq!(n, 8);
        assert_eq!(
            vlc_memstream_vprintf(&mut ms, format_args!(" hex={:#x}", 0x2a)),
            9
        );

        FmtWrite::write_str(&mut ms, "; ").unwrap();
        IoWrite::write_all(&mut ms, b"ok").unwrap();
        IoWrite::flush(&mut ms).unwrap();

        let text = ms.into_string().unwrap();
        assert_eq!(text, "count=42 hex=0x2a; ok");
    }

    #[test]
    fn unopened_stream_returns_eof_and_zero_writes() {
        let mut ms = VlcMemstream::default();
        assert!(!ms.is_open());
        assert_eq!(vlc_memstream_flush(&mut ms), EOF);
        assert_eq!(vlc_memstream_write(&mut ms, b"abc"), 0);
        assert_eq!(vlc_memstream_putc(&mut ms, b'x' as i32), EOF);
        assert_eq!(vlc_memstream_puts(&mut ms, "abc"), EOF);
        assert_eq!(vlc_memstream_puts_len(&mut ms, b"abc"), EOF);
        assert_eq!(vlc_memstream_printf(&mut ms, format_args!("x")), EOF);
        assert_eq!(vlc_memstream_close(&mut ms), EOF);
        assert!(IoWrite::write(&mut ms, b"a").is_err());
    }

    #[test]
    fn zero_length_and_embedded_nul_bytes() {
        let mut ms = VlcMemstream::new();
        assert_eq!(vlc_memstream_write(&mut ms, b""), 0);
        assert_eq!(vlc_memstream_puts(&mut ms, ""), 0);
        assert_eq!(vlc_memstream_puts_len(&mut ms, b""), 0);
        assert_eq!(ms.len(), 0);

        let blob = b"a\0b\xffc";
        assert_eq!(vlc_memstream_write(&mut ms, blob), blob.len());
        assert_eq!(ms.length, 5);
        assert_eq!(ms.into_bytes().unwrap(), blob);
    }

    #[test]
    fn arithmetic_overflow_sets_sticky_error_and_discards_on_close() {
        let mut ms = VlcMemstream::new();
        assert_eq!(vlc_memstream_puts(&mut ms, "prefix"), 0);

        // Simulate length near usize::MAX so checked_add(len + 1) overflows.
        ms.length = usize::MAX - 2;
        assert_eq!(vlc_memstream_write(&mut ms, b"abcd"), 0);
        assert!(ms.has_error());
        assert_eq!(ms.length, usize::MAX);
        assert_eq!(vlc_memstream_flush(&mut ms), EOF);
        assert_eq!(vlc_memstream_putc(&mut ms, b'z' as i32), EOF);
        assert_eq!(vlc_memstream_close(&mut ms), EOF);
        assert_eq!(ms.as_bytes(), None);
    }
}
