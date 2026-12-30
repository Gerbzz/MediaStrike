//! Pure-Rust port of `videolan/vlc` `modules/spu/dynamicoverlay/dynamicoverlay_buffer.c`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2008-2009 VLC authors and VideoLAN
//! Authors: Søren Bøg <avacore@videolan.org>, Jean-Paul Saman <jpsaman@videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Minimum allocation size when expanding [`Buffer`] (matches upstream `1024`).
pub const BUFFER_INITIAL_CAPACITY: usize = 1024;

/// Command and response buffer (`buffer_t` from `dynamicoverlay.h`).
///
/// Stores incoming/outgoing byte data in a contiguous allocation (`memory` of
/// `size` bytes), tracking the start of unread data at offset `begin` and the
/// active payload length in `length`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buffer {
    /// Size of the allocated memory (`i_size`).
    pub size: usize,
    /// Length of the stored data (`i_length`).
    pub length: usize,
    /// Offset of the start of stored data relative to `memory` (`p_begin - p_memory`).
    pub begin: usize,
    /// Allocated backing storage (`p_memory`).
    pub memory: Vec<u8>,
}

/// Upstream C type alias (`buffer_t`).
pub type buffer_t = Buffer;

#[inline]
fn is_c_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

impl Buffer {
    /// Creates a new unallocated, zeroed [`Buffer`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes or resets the buffer to an empty unallocated state (`BufferInit`).
    pub fn init(&mut self) -> VlcResult<()> {
        self.size = 0;
        self.length = 0;
        self.begin = 0;
        self.memory = Vec::new();
        Ok(())
    }

    /// Releases the buffer's backing memory (`BufferDestroy`).
    pub fn destroy(&mut self) -> VlcResult<()> {
        self.memory = Vec::new();
        self.size = 0;
        self.length = 0;
        self.begin = 0;
        Ok(())
    }

    /// Returns the active unread bytes currently stored in the buffer.
    pub fn as_bytes(&self) -> &[u8] {
        let start = self.begin.min(self.memory.len());
        let end = start.saturating_add(self.length).min(self.memory.len());
        &self.memory[start..end]
    }

    /// Returns `true` if no unread bytes are stored in the buffer.
    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Returns the number of unread bytes currently stored in the buffer.
    pub fn len(&self) -> usize {
        self.length
    }

    /// Returns the offset (relative to `begin`) of the first non-whitespace,
    /// non-NUL byte in the active buffer, if one exists.
    pub fn get_token_offset(&self) -> Option<usize> {
        self.as_bytes()
            .iter()
            .position(|&b| !is_c_space(b) && b != b'\0')
    }

    /// Returns a slice starting at the first non-whitespace, non-NUL token byte
    /// in the active buffer (`BufferGetToken`), or `None` if no token is present.
    pub fn get_token(&self) -> Option<&[u8]> {
        let data = self.as_bytes();
        let offset = data.iter().position(|&b| !is_c_space(b) && b != b'\0')?;
        Some(&data[offset..])
    }

    /// Appends `data` to the end of the buffer (`BufferAdd`), compacting unread
    /// data to the start of the allocation or growing capacity by powers of two
    /// (starting at [`BUFFER_INITIAL_CAPACITY`]) as needed.
    pub fn add(&mut self, data: &[u8]) -> VlcResult<()> {
        let len = data.len();
        let used_tail = self.begin.checked_add(self.length).ok_or(VlcError::NoMem)?;
        let tail_space = self.size.saturating_sub(used_tail);

        if tail_space < len {
            // We'll have to do some rearranging to fit the new data.
            let total_free = self.size.saturating_sub(self.length);
            if total_free >= len && self.size == self.memory.len() {
                // We have room in the current buffer, just need to move it.
                if self.length > 0 && self.begin > 0 {
                    let src_end = self.begin + self.length;
                    self.memory.copy_within(self.begin..src_end, 0);
                }
                self.begin = 0;
            } else {
                // We need a bigger buffer.
                let required = self.length.checked_add(len).ok_or(VlcError::NoMem)?;
                let mut new_size = BUFFER_INITIAL_CAPACITY;
                while new_size < required {
                    new_size = new_size.checked_mul(2).ok_or(VlcError::NoMem)?;
                }

                let mut new_memory = Vec::new();
                new_memory
                    .try_reserve_exact(new_size)
                    .map_err(|_| VlcError::NoMem)?;
                new_memory.resize(new_size, 0);

                if self.length > 0 {
                    let src_end = self.begin.checked_add(self.length).ok_or(VlcError::NoMem)?;
                    if src_end > self.memory.len() {
                        return Err(VlcError::InvalidArg(
                            "buffer bounds exceed allocated memory".to_string(),
                        ));
                    }
                    new_memory[..self.length].copy_from_slice(&self.memory[self.begin..src_end]);
                }

                self.memory = new_memory;
                self.begin = 0;
                self.size = new_size;
            }
        }

        if len > 0 {
            let dst_start = self.begin + self.length;
            let dst_end = dst_start + len;
            self.memory[dst_start..dst_end].copy_from_slice(data);
            self.length += len;
        }

        Ok(())
    }

    /// Formats `args` and appends the resulting UTF-8 bytes (`BufferPrintf`).
    pub fn printf(&mut self, args: fmt::Arguments<'_>) -> VlcResult<()> {
        let formatted = fmt::format(args);
        self.add(formatted.as_bytes())
    }

    /// Removes `len` bytes from the front of the buffer (`BufferDel`).
    ///
    /// When the buffer becomes empty, the read offset resets to `0`.
    pub fn del(&mut self, len: usize) -> VlcResult<()> {
        if len > self.length {
            return Err(VlcError::InvalidArg(format!(
                "cannot delete {len} bytes from buffer of length {}",
                self.length
            )));
        }

        self.length -= len;
        if self.length == 0 {
            // No data, we can reset the buffer now.
            self.begin = 0;
        } else {
            self.begin += len;
        }
        Ok(())
    }
}

impl fmt::Write for Buffer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.add(s.as_bytes()).map_err(|_| fmt::Error)
    }
}

/// Initializes a command/response buffer (`BufferInit`).
pub fn BufferInit(buffer: &mut Buffer) -> VlcResult<()> {
    buffer.init()
}

/// Destroys a command/response buffer and frees its storage (`BufferDestroy`).
pub fn BufferDestroy(buffer: &mut Buffer) -> VlcResult<()> {
    buffer.destroy()
}

/// Finds the first non-whitespace, non-NUL token slice in `buffer` (`BufferGetToken`).
pub fn BufferGetToken(buffer: &Buffer) -> Option<&[u8]> {
    buffer.get_token()
}

/// Appends raw bytes to `buffer` (`BufferAdd`).
pub fn BufferAdd(buffer: &mut Buffer, data: &[u8]) -> VlcResult<()> {
    buffer.add(data)
}

/// Appends formatted text to `buffer` (`BufferPrintf`).
pub fn BufferPrintf(buffer: &mut Buffer, args: fmt::Arguments<'_>) -> VlcResult<()> {
    buffer.printf(args)
}

/// Consumes `len` bytes from the start of `buffer` (`BufferDel`).
pub fn BufferDel(buffer: &mut Buffer, len: usize) -> VlcResult<()> {
    buffer.del(len)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    #[test]
    fn init_add_del_and_destroy_lifecycle() {
        let mut buf = Buffer::new();
        assert_eq!(BufferInit(&mut buf), Ok(()));
        assert!(buf.is_empty());
        assert_eq!(buf.size, 0);

        assert_eq!(BufferAdd(&mut buf, b"DataSharedMem 1\n"), Ok(()));
        assert_eq!(buf.len(), 16);
        assert_eq!(buf.size, BUFFER_INITIAL_CAPACITY);
        assert_eq!(buf.as_bytes(), b"DataSharedMem 1\n");

        // Partial delete advances `begin`.
        assert_eq!(BufferDel(&mut buf, 4), Ok(()));
        assert_eq!(buf.begin, 4);
        assert_eq!(buf.len(), 12);
        assert_eq!(buf.as_bytes(), b"SharedMem 1\n");

        // Full delete resets `begin` back to 0.
        assert_eq!(BufferDel(&mut buf, 12), Ok(()));
        assert_eq!(buf.begin, 0);
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());

        assert_eq!(BufferDestroy(&mut buf), Ok(()));
        assert_eq!(buf.size, 0);
        assert!(buf.memory.is_empty());
    }

    #[test]
    fn compaction_and_power_of_two_growth() {
        let mut buf = Buffer::new();
        BufferInit(&mut buf).unwrap();

        let first = vec![b'A'; 600];
        BufferAdd(&mut buf, &first).unwrap();
        assert_eq!(buf.size, 1024);

        BufferDel(&mut buf, 500).unwrap();
        assert_eq!(buf.begin, 500);
        assert_eq!(buf.len(), 100);

        // Adding 600 bytes exceeds remaining tail (424) but fits after compaction (100 + 600 <= 1024).
        let second = vec![b'B'; 600];
        BufferAdd(&mut buf, &second).unwrap();
        assert_eq!(buf.size, 1024);
        assert_eq!(buf.begin, 0);
        assert_eq!(buf.len(), 700);
        assert_eq!(&buf.as_bytes()[..100], &vec![b'A'; 100][..]);
        assert_eq!(&buf.as_bytes()[100..], &second[..]);

        // Adding another 600 bytes requires 1300 total -> doubles 1024 to 2048.
        BufferAdd(&mut buf, &second).unwrap();
        assert_eq!(buf.size, 2048);
        assert_eq!(buf.begin, 0);
        assert_eq!(buf.len(), 1300);
    }

    #[test]
    fn get_token_skips_whitespace_and_nul() {
        let mut buf = Buffer::new();
        BufferInit(&mut buf).unwrap();
        assert_eq!(BufferGetToken(&buf), None);

        BufferAdd(&mut buf, b"  \t\r\n\x0b\x0c\0  ").unwrap();
        assert_eq!(BufferGetToken(&buf), None);

        BufferAdd(&mut buf, b"GenImage 42\n").unwrap();
        assert_eq!(BufferGetToken(&buf), Some(&b"GenImage 42\n"[..]));
        assert_eq!(buf.get_token_offset(), Some(10));
    }

    #[test]
    fn printf_fmt_write_and_del_bounds_check() {
        let mut buf = Buffer::new();
        BufferInit(&mut buf).unwrap();

        BufferPrintf(&mut buf, format_args!("SUCCESS: {}\n", 7)).unwrap();
        write!(buf, "ALPHA {}", 255).unwrap();
        assert_eq!(buf.as_bytes(), b"SUCCESS: 7\nALPHA 255");

        let err = BufferDel(&mut buf, 999).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
