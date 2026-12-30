//! Pure-Rust port of `videolan/vlc` `modules/access/mms/buffer.h` (and its buffer
//! contract from `modules/access/mms/buffer.c`).
//!
//! Upstream provenance:
//! - File: `modules/access/mms/buffer.h`
//! - Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Default initial allocation size (in bytes) when `default_size <= 0`.
pub const VAR_BUFFER_DEFAULT_SIZE: usize = 2048;

/// Growth increment (in bytes) when appending past current capacity.
pub const VAR_BUFFER_GROW_STEP: usize = 1024;

/// GUID structure mirroring `vlc_guid_t` as decoded by `var_buffer_getguid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// Variable-size little-endian byte buffer for MMS protocol serialization and parsing,
/// mirroring `var_buffer_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VarBuffer {
    data: Vec<u8>,
    read_pos: usize,
}

impl VarBuffer {
    /// Creates an empty, uninitialized buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes the buffer for writing with at least `default_size` capacity
    /// (falling back to [`VAR_BUFFER_DEFAULT_SIZE`] when `default_size <= 0`).
    pub fn init_write(&mut self, default_size: i32) {
        let cap = if default_size > 0 {
            default_size as usize
        } else {
            VAR_BUFFER_DEFAULT_SIZE
        };
        self.data = Vec::with_capacity(cap);
        self.read_pos = 0;
    }

    /// Resets the write position to zero while preserving or growing capacity to at
    /// least `default_size` (or [`VAR_BUFFER_DEFAULT_SIZE`] when `default_size <= 0`).
    pub fn reinit_write(&mut self, default_size: i32) {
        self.data.clear();
        self.read_pos = 0;
        let target_cap = if default_size > 0 {
            default_size as usize
        } else {
            VAR_BUFFER_DEFAULT_SIZE
        };
        if self.data.capacity() < target_cap {
            self.data.reserve(target_cap);
        }
    }

    /// Initializes the buffer for reading over a copy of `data`, resetting the read cursor.
    pub fn init_read(&mut self, data: &[u8]) {
        self.data = data.to_vec();
        self.read_pos = 0;
    }

    /// Frees the internal byte storage and resets the cursor.
    pub fn free(&mut self) {
        self.data = Vec::new();
        self.read_pos = 0;
    }

    /// Returns the written bytes (or full source slice in read mode).
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Returns the unread slice in read mode.
    pub fn remaining_slice(&self) -> &[u8] {
        if self.read_pos >= self.data.len() {
            &[]
        } else {
            &self.data[self.read_pos..]
        }
    }

    /// Returns the total number of bytes stored in the buffer (`i_data` in write mode).
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if no bytes are stored in the buffer.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the current allocated capacity (`i_size` in write mode).
    pub fn capacity(&self) -> usize {
        self.data.capacity()
    }

    /// Returns the current read offset (`i_data` in read mode).
    pub fn read_pos(&self) -> usize {
        self.read_pos
    }

    /// Appends a single byte (`var_buffer_add8`).
    pub fn add8(&mut self, byte: u8) {
        if self.data.len() >= self.data.capacity() {
            self.data.reserve(VAR_BUFFER_GROW_STEP);
        }
        self.data.push(byte);
    }

    /// Appends a 16-bit unsigned integer in little-endian byte order (`var_buffer_add16`).
    pub fn add16(&mut self, word: u16) {
        self.add8((word & 0xff) as u8);
        self.add8(((word >> 8) & 0xff) as u8);
    }

    /// Appends a 32-bit unsigned integer in little-endian byte order (`var_buffer_add32`).
    pub fn add32(&mut self, dword: u32) {
        self.add16((dword & 0xffff) as u16);
        self.add16(((dword >> 16) & 0xffff) as u16);
    }

    /// Appends a 64-bit unsigned integer in little-endian byte order (`var_buffer_add64`).
    pub fn add64(&mut self, qword: u64) {
        self.add32((qword & 0xffff_ffff) as u32);
        self.add32(((qword >> 32) & 0xffff_ffff) as u32);
    }

    /// Appends a raw byte slice (`var_buffer_addmemory`).
    pub fn add_memory(&mut self, mem: &[u8]) {
        if self.data.len().saturating_add(mem.len()) >= self.data.capacity() {
            self.data.reserve(mem.len().saturating_add(VAR_BUFFER_GROW_STEP));
        }
        self.data.extend_from_slice(mem);
    }

    /// Encodes `text` as NUL-terminated UTF-16LE code units (`var_buffer_addUTF16`).
    /// When `text` is `None`, writes only the terminating `0x0000` code unit.
    pub fn add_utf16(&mut self, text: Option<&str>) {
        if let Some(s) = text {
            for unit in s.encode_utf16() {
                self.add16(unit);
            }
        }
        self.add16(0);
    }

    /// Reads one byte, returning `0` if at or past the end (`var_buffer_get8`).
    pub fn get8(&mut self) -> u8 {
        if self.read_pos >= self.data.len() {
            return 0;
        }
        let byte = self.data[self.read_pos];
        self.read_pos += 1;
        byte
    }

    /// Reads a little-endian `u16`, zero-padding past EOF (`var_buffer_get16`).
    pub fn get16(&mut self) -> u16 {
        let b1 = self.get8() as u16;
        let b2 = self.get8() as u16;
        b1 | (b2 << 8)
    }

    /// Reads a little-endian `u32`, zero-padding past EOF (`var_buffer_get32`).
    pub fn get32(&mut self) -> u32 {
        let w1 = self.get16() as u32;
        let w2 = self.get16() as u32;
        w1 | (w2 << 16)
    }

    /// Reads a little-endian `u64`, zero-padding past EOF (`var_buffer_get64`).
    pub fn get64(&mut self) -> u64 {
        let d1 = self.get32() as u64;
        let d2 = self.get32() as u64;
        d1 | (d2 << 32)
    }

    /// Reads up to `len` bytes into `dst` (or skips `len` bytes when `dst` is `None`),
    /// returning the number of bytes actually consumed (`var_buffer_getmemory`).
    pub fn get_memory(&mut self, dst: Option<&mut [u8]>, len: usize) -> usize {
        let avail = self.remain();
        let copy_len = match dst {
            Some(out) => {
                let n = len.min(avail).min(out.len());
                if n > 0 {
                    out[..n].copy_from_slice(&self.data[self.read_pos..self.read_pos + n]);
                }
                n
            }
            None => len.min(avail),
        };
        self.read_pos += copy_len;
        copy_len
    }

    /// Strictly reads `dst.len()` bytes, returning `Err(VlcError::Eof)` if insufficient
    /// bytes remain without advancing the cursor.
    pub fn try_get_exact(&mut self, dst: &mut [u8]) -> VlcResult<()> {
        if self.remain() < dst.len() {
            return Err(VlcError::Eof);
        }
        let n = dst.len();
        dst.copy_from_slice(&self.data[self.read_pos..self.read_pos + n]);
        self.read_pos += n;
        Ok(())
    }

    /// Returns `true` if the read cursor has reached or passed the end (`var_buffer_readempty`).
    pub fn read_empty(&self) -> bool {
        self.read_pos >= self.data.len()
    }

    /// Reads a `VlcGuid` (`var_buffer_getguid`).
    pub fn get_guid(&mut self) -> VlcGuid {
        let data1 = self.get32();
        let data2 = self.get16();
        let data3 = self.get16();
        let mut data4 = [0u8; 8];
        for slot in &mut data4 {
            *slot = self.get8();
        }
        VlcGuid {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Returns the number of unread bytes remaining (`var_buffer_remain`).
    pub fn remain(&self) -> usize {
        self.data.len().saturating_sub(self.read_pos)
    }
}

/// C-style wrapper for [`VarBuffer::init_write`].
pub fn var_buffer_initwrite(buf: &mut VarBuffer, default_size: i32) -> VlcResult<()> {
    buf.init_write(default_size);
    Ok(())
}

/// C-style wrapper for [`VarBuffer::reinit_write`].
pub fn var_buffer_reinitwrite(buf: &mut VarBuffer, default_size: i32) -> VlcResult<()> {
    buf.reinit_write(default_size);
    Ok(())
}

/// C-style wrapper for [`VarBuffer::add8`].
pub fn var_buffer_add8(buf: &mut VarBuffer, byte: u8) {
    buf.add8(byte);
}

/// C-style wrapper for [`VarBuffer::add16`].
pub fn var_buffer_add16(buf: &mut VarBuffer, word: u16) {
    buf.add16(word);
}

/// C-style wrapper for [`VarBuffer::add32`].
pub fn var_buffer_add32(buf: &mut VarBuffer, dword: u32) {
    buf.add32(dword);
}

/// C-style wrapper for [`VarBuffer::add64`].
pub fn var_buffer_add64(buf: &mut VarBuffer, qword: u64) {
    buf.add64(qword);
}

/// C-style wrapper for [`VarBuffer::add_memory`].
pub fn var_buffer_addmemory(buf: &mut VarBuffer, mem: &[u8]) {
    buf.add_memory(mem);
}

/// C-style wrapper for [`VarBuffer::add_utf16`].
pub fn var_buffer_add_utf16(buf: &mut VarBuffer, text: Option<&str>) {
    buf.add_utf16(text);
}

/// C-style wrapper for [`VarBuffer::free`].
pub fn var_buffer_free(buf: &mut VarBuffer) {
    buf.free();
}

/// C-style wrapper for [`VarBuffer::init_read`].
pub fn var_buffer_initread(buf: &mut VarBuffer, data: &[u8]) {
    buf.init_read(data);
}

/// C-style wrapper for [`VarBuffer::get8`].
pub fn var_buffer_get8(buf: &mut VarBuffer) -> u8 {
    buf.get8()
}

/// C-style wrapper for [`VarBuffer::get16`].
pub fn var_buffer_get16(buf: &mut VarBuffer) -> u16 {
    buf.get16()
}

/// C-style wrapper for [`VarBuffer::get32`].
pub fn var_buffer_get32(buf: &mut VarBuffer) -> u32 {
    buf.get32()
}

/// C-style wrapper for [`VarBuffer::get64`].
pub fn var_buffer_get64(buf: &mut VarBuffer) -> u64 {
    buf.get64()
}

/// C-style wrapper for [`VarBuffer::get_memory`].
pub fn var_buffer_getmemory(buf: &mut VarBuffer, dst: Option<&mut [u8]>, len: i64) -> usize {
    if len <= 0 {
        return 0;
    }
    buf.get_memory(dst, len as usize)
}

/// C-style wrapper for [`VarBuffer::read_empty`].
pub fn var_buffer_readempty(buf: &VarBuffer) -> bool {
    buf.read_empty()
}

/// C-style wrapper for [`VarBuffer::get_guid`].
pub fn var_buffer_getguid(buf: &mut VarBuffer, guid: &mut VlcGuid) {
    *guid = buf.get_guid();
}

/// C-style wrapper for [`VarBuffer::remain`].
pub fn var_buffer_remain(buf: &VarBuffer) -> usize {
    buf.remain()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_integers_roundtrip_little_endian() {
        let mut wbuf = VarBuffer::new();
        assert!(var_buffer_initwrite(&mut wbuf, 0).is_ok());
        assert!(wbuf.capacity() >= VAR_BUFFER_DEFAULT_SIZE);

        var_buffer_add8(&mut wbuf, 0xAB);
        var_buffer_add16(&mut wbuf, 0x1234);
        var_buffer_add32(&mut wbuf, 0x89AB_CDEF);
        var_buffer_add64(&mut wbuf, 0x0123_4567_89AB_CDEF);

        assert_eq!(wbuf.len(), 1 + 2 + 4 + 8);
        assert_eq!(&wbuf.as_slice()[0..3], &[0xAB, 0x34, 0x12]);

        let mut rbuf = VarBuffer::new();
        var_buffer_initread(&mut rbuf, wbuf.as_slice());
        assert_eq!(var_buffer_remain(&rbuf), 15);
        assert!(!var_buffer_readempty(&rbuf));

        assert_eq!(var_buffer_get8(&mut rbuf), 0xAB);
        assert_eq!(var_buffer_get16(&mut rbuf), 0x1234);
        assert_eq!(var_buffer_get32(&mut rbuf), 0x89AB_CDEF);
        assert_eq!(var_buffer_get64(&mut rbuf), 0x0123_4567_89AB_CDEF);
        assert_eq!(var_buffer_remain(&rbuf), 0);
        assert!(var_buffer_readempty(&rbuf));
        assert_eq!(var_buffer_get8(&mut rbuf), 0);
    }

    #[test]
    fn add_utf16_and_reinitwrite() {
        let mut buf = VarBuffer::new();
        buf.init_write(16);
        var_buffer_add_utf16(&mut buf, Some("MMS"));
        assert_eq!(buf.as_slice(), &[b'M', 0, b'M', 0, b'S', 0, 0, 0]);

        assert!(var_buffer_reinitwrite(&mut buf, 4096).is_ok());
        assert_eq!(buf.len(), 0);
        assert!(buf.capacity() >= 4096);

        var_buffer_add_utf16(&mut buf, None);
        assert_eq!(buf.as_slice(), &[0, 0]);
        var_buffer_free(&mut buf);
        assert!(buf.is_empty());
    }

    #[test]
    fn get_memory_and_guid_and_eof_guard() {
        let mut wbuf = VarBuffer::new();
        wbuf.init_write(64);
        var_buffer_addmemory(&mut wbuf, &[1, 2, 3, 4]);
        // Append a 16-byte GUID
        wbuf.add32(0x1122_3344);
        wbuf.add16(0x5566);
        wbuf.add16(0x7788);
        wbuf.add_memory(&[0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00]);

        let mut rbuf = VarBuffer::new();
        var_buffer_initread(&mut rbuf, wbuf.as_slice());

        let mut head = [0u8; 2];
        assert_eq!(var_buffer_getmemory(&mut rbuf, Some(&mut head), 2), 2);
        assert_eq!(head, [1, 2]);
        // Skip 2 bytes using None destination
        assert_eq!(var_buffer_getmemory(&mut rbuf, None, 2), 2);

        let mut guid = VlcGuid::default();
        var_buffer_getguid(&mut rbuf, &mut guid);
        assert_eq!(
            guid,
            VlcGuid {
                data1: 0x1122_3344,
                data2: 0x5566,
                data3: 0x7788,
                data4: [0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF, 0x00],
            }
        );
        assert!(rbuf.read_empty());

        let mut exact = [0u8; 4];
        assert_eq!(rbuf.try_get_exact(&mut exact), Err(VlcError::Eof));
    }
}
