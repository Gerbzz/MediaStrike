//! Pure-Rust port of `videolan/vlc` `modules/demux/subtitle_helper.h` (subtitle helper functions).
//!
//! Upstream provenance:
//! - File: `modules/demux/subtitle_helper.h`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides [`peek_readline`] (and byte-level / error-propagating variants) mirroring VLC's
//! `peek_Readline(stream_t *p_demuxstream, uint64_t *pi_offset)`, which peeks ahead from a
//! byte stream at an explicit offset without advancing the stream's own read cursor, extracts
//! the next line via memory-stream line-reading semantics, and advances `*offset`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::io::Cursor;

/// Peek window size beyond `*offset` used by `peek_Readline` in `modules/demux/subtitle_helper.h`.
pub const PEEK_READLINE_CHUNK_SIZE: usize = 2048;

/// Minimal stream interface required by [`peek_readline`], mirroring `vlc_stream_Peek`.
pub trait PeekStream {
    /// Returns a slice of buffered bytes starting at stream offset `0`, peeking up to `len`
    /// bytes without advancing the underlying stream position.
    ///
    /// Fewer than `len` bytes may be returned when the end of stream is reached.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
}

impl PeekStream for &[u8] {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = len.min(self.len());
        Ok(&self[..end])
    }
}

impl PeekStream for Vec<u8> {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = len.min(self.len());
        Ok(&self[..end])
    }
}

impl PeekStream for Cursor<&[u8]> {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let data = *self.get_ref();
        let end = len.min(data.len());
        Ok(&data[..end])
    }
}

impl PeekStream for Cursor<Vec<u8>> {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let data = self.get_ref();
        let end = len.min(data.len());
        Ok(&data[..end])
    }
}

/// Peeks the next line from `stream` starting at `*offset` and advances `*offset` past the
/// consumed line ending, mirroring `peek_Readline(stream_t *, uint64_t *)`.
///
/// Returns `Ok(None)` when `*offset` is at or beyond EOF (or if no bytes remain), and
/// propagates underlying [`PeekStream::peek`] errors.
pub fn try_peek_readline<S: PeekStream + ?Sized>(
    stream: &mut S,
    offset: &mut u64,
) -> VlcResult<Option<String>> {
    let Some(bytes) = try_peek_readline_bytes(stream, offset)? else {
        return Ok(None);
    };
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

/// Peeks the next line as a `String` from `stream` starting at `*offset` and advances
/// `*offset`, returning `None` on EOF or stream peek error (matching C `peek_Readline`
/// returning `NULL`).
pub fn peek_readline<S: PeekStream + ?Sized>(
    stream: &mut S,
    offset: &mut u64,
) -> Option<String> {
    try_peek_readline(stream, offset).ok().flatten()
}

/// Byte-preserving equivalent of [`peek_readline`], returning `None` on EOF or stream peek
/// error while advancing `*offset` by the exact number of bytes consumed from the stream.
///
/// Preserves raw non-UTF-8 bytes (such as legacy CP1252/ISO-8859-1 subtitle files) and decodes
/// UTF-16LE/UTF-16BE streams to UTF-8 when a UTF-16 BOM (`0xFF 0xFE` / `0xFE 0xFF`) is
/// present at `*offset`, matching `vlc_stream_ReadLine` on a memory stream.
pub fn peek_readline_bytes<S: PeekStream + ?Sized>(
    stream: &mut S,
    offset: &mut u64,
) -> Option<Vec<u8>> {
    try_peek_readline_bytes(stream, offset).ok().flatten()
}

fn try_peek_readline_bytes<S: PeekStream + ?Sized>(
    stream: &mut S,
    offset: &mut u64,
) -> VlcResult<Option<Vec<u8>>> {
    let Ok(off) = usize::try_from(*offset) else {
        return Err(VlcError::InvalidArg("stream offset overflows usize".to_owned()));
    };

    let peek_target = off.saturating_add(PEEK_READLINE_CHUNK_SIZE);
    let peeked = stream.peek(peek_target)?;

    if peeked.len() < off {
        return Ok(None);
    }

    let buf = &peeked[off..];
    let Some((line, consumed)) = read_line_from_memory_slice(buf) else {
        return Ok(None);
    };

    *offset = offset.saturating_add(consumed as u64);
    Ok(Some(line))
}

/// Mirrors `vlc_stream_MemoryNew(p_demuxstream, &p_peek[*pi_offset], i_bufsize, true)`
/// followed by `vlc_stream_ReadLine` and `vlc_stream_Tell`.
fn read_line_from_memory_slice(buf: &[u8]) -> Option<(Vec<u8>, usize)> {
    if buf.is_empty() {
        return None;
    }

    // `vlc_stream_ReadLine` checks for a UTF-16 BOM when `vlc_stream_Tell(s) == 0`.
    if buf.len() >= 2 && (buf[..2] == [0xFF, 0xFE] || buf[..2] == [0xFE, 0xFF]) {
        let little_endian = buf[0] == 0xFF;
        return read_utf16_line(buf, little_endian);
    }

    // Single-byte / UTF-8 path: VLC checks LF before CR so CRLF is consumed together.
    let consumed = if let Some(pos) = buf.iter().position(|&b| b == b'\n') {
        pos + 1
    } else if let Some(pos) = buf.iter().position(|&b| b == b'\r') {
        pos + 1
    } else {
        buf.len()
    };

    let mut line = buf[..consumed].to_vec();
    while matches!(line.last(), Some(b'\r' | b'\n')) {
        line.pop();
    }

    Some((line, consumed))
}

fn read_utf16_line(buf: &[u8], little_endian: bool) -> Option<(Vec<u8>, usize)> {
    // Keep to 2-byte UTF-16 character width boundary (matching `stream.c`).
    let aligned_len = buf.len() & !1;
    if aligned_len < 2 {
        return None;
    }

    let read_unit = |pair: &[u8]| -> u16 {
        if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        }
    };

    let units: Vec<u16> = buf[..aligned_len].chunks_exact(2).map(read_unit).collect();

    let unit_consumed = if let Some(pos) = units.iter().position(|&u| u == 0x000A) {
        pos + 1
    } else if let Some(pos) = units.iter().position(|&u| u == 0x000D) {
        pos + 1
    } else {
        units.len()
    };

    // Skip the leading BOM code unit (0xFEFF) when converting to UTF-8, matching `vlc_iconv`.
    let start_unit = usize::from(units.first() == Some(&0xFEFF));
    let mut text: String = char::decode_utf16(units[start_unit..unit_consumed].iter().copied())
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect();

    while text.ends_with(['\r', '\n']) {
        text.pop();
    }

    Some((text.into_bytes(), unit_consumed * 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingStream;

    impl PeekStream for FailingStream {
        fn peek(&mut self, _len: usize) -> VlcResult<&[u8]> {
            Err(VlcError::Io("simulated read failure".to_owned()))
        }
    }

    #[test]
    fn reads_crlf_lf_cr_and_eof_lines_and_tracks_offset() {
        let mut data: &[u8] = b"1\r\n00:00:01,000 --> 00:00:02,000\n\r\nHello world\rLast";
        let mut offset = 0_u64;

        assert_eq!(peek_readline(&mut data, &mut offset).as_deref(), Some("1"));
        assert_eq!(offset, 3);

        assert_eq!(
            peek_readline(&mut data, &mut offset).as_deref(),
            Some("00:00:01,000 --> 00:00:02,000")
        );
        assert_eq!(offset, 33);

        assert_eq!(peek_readline(&mut data, &mut offset).as_deref(), Some(""));
        assert_eq!(offset, 35);

        assert_eq!(
            peek_readline(&mut data, &mut offset).as_deref(),
            Some("Hello world")
        );
        assert_eq!(offset, 47);

        assert_eq!(peek_readline(&mut data, &mut offset).as_deref(), Some("Last"));
        assert_eq!(offset, 51);

        assert_eq!(peek_readline(&mut data, &mut offset), None);
        assert_eq!(offset, 51);
    }

    #[test]
    fn respects_chunk_limit_beyond_offset() {
        let mut buf = vec![b'a'; PEEK_READLINE_CHUNK_SIZE + 64];
        buf[PEEK_READLINE_CHUNK_SIZE + 10] = b'\n';
        let mut offset = 0_u64;

        let first = peek_readline(&mut buf, &mut offset).expect("first chunk");
        assert_eq!(first.len(), PEEK_READLINE_CHUNK_SIZE);
        assert_eq!(offset, PEEK_READLINE_CHUNK_SIZE as u64);

        let second = peek_readline(&mut buf, &mut offset).expect("second chunk up to LF");
        assert_eq!(second, "aaaaaaaaaa");
        assert_eq!(offset, (PEEK_READLINE_CHUNK_SIZE + 11) as u64);
    }

    #[test]
    fn handles_offset_past_eof_and_stream_errors() {
        let mut data: &[u8] = b"short";
        let mut offset = 100_u64;
        assert_eq!(peek_readline(&mut data, &mut offset), None);
        assert_eq!(offset, 100);

        let mut failing = FailingStream;
        let mut err_offset = 0_u64;
        assert!(matches!(
            try_peek_readline(&mut failing, &mut err_offset),
            Err(VlcError::Io(_))
        ));
        assert_eq!(peek_readline(&mut failing, &mut err_offset), None);
        assert_eq!(err_offset, 0);
    }

    #[test]
    fn preserves_raw_bytes_and_decodes_utf16_bom_line() {
        let mut raw: &[u8] = b"\xE9\xE0\n";
        let mut offset = 0_u64;
        assert_eq!(peek_readline_bytes(&mut raw, &mut offset), Some(vec![0xE9, 0xE0]));
        assert_eq!(offset, 3);

        // UTF-16LE BOM + "Hi\r\n"
        let mut utf16le: &[u8] = &[0xFF, 0xFE, b'H', 0x00, b'i', 0x00, b'\r', 0x00, b'\n', 0x00];
        let mut u_offset = 0_u64;
        assert_eq!(
            peek_readline(&mut utf16le, &mut u_offset).as_deref(),
            Some("Hi")
        );
        assert_eq!(u_offset, 10);
    }
}
