//! Pure-Rust port of `videolan/vlc` `modules/access/mms/buffer.c` (and `buffer.h`).
//!
//! Copyright (C) 2001-2004 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) or GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), matching upstream `videolan/vlc` provenance.
//!
//! Variable-sized little-endian read/write byte buffer used by the MMS access
//! module for building MMS protocol command packets and parsing ASF/MMS headers.

use crate::prelude::*;

/// Default initial allocation size in bytes when `default_size <= 0`.
pub const VAR_BUFFER_DEFAULT_SIZE: usize = 2048;

/// Chunk increment in bytes used when growing a write buffer.
pub const VAR_BUFFER_GROW_STEP: usize = 1024;

/// 128-bit Microsoft/ASF GUID (`vlc_guid_t` from `include/vlc_codecs.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    /// Creates a new [`VlcGuid`] from its raw components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// Variable-size byte buffer for MMS packet serialization and deserialization
/// (`var_buffer_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VarBuffer {
    /// Backing storage (`p_data`).
    ///
    /// In write mode, `data.len()` corresponds to `i_data` and `data.capacity()`
    /// corresponds to `i_size`. In read mode, `data.len()` corresponds to
    /// `i_size` and `read_pos` corresponds to `i_data`.
    data: Vec<u8>,
    /// Current read cursor in read mode.
    read_pos: usize,
}

impl VarBuffer {
    /// Creates an empty, unallocated buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a read-mode buffer initialized with a copy of `data`.
    pub fn from_slice(data: &[u8]) -> Self {
        Self {
            data: data.to_vec(),
            read_pos: 0,
        }
    }

    /// Creates a read-mode buffer taking ownership of `data`.
    pub fn from_vec(data: Vec<u8>) -> Self {
        Self { data, read_pos: 0 }
    }

    /// Initializes the buffer for writing with at least `default_size` bytes
    /// of capacity (defaulting to [`VAR_BUFFER_DEFAULT_SIZE`] when `<= 0`).
    pub fn init_write(&mut self, default_size: i32) -> VlcResult<()> {
        let cap = if default_size > 0 {
            default_size as usize
        } else {
            VAR_BUFFER_DEFAULT_SIZE
        };
        self.data = Vec::new();
        self.read_pos = 0;
        self.data.try_reserve(cap).map_err(|_| VlcError::NoMem)
    }

    /// Resets the buffer for writing, growing or allocating if needed so that
    /// its capacity meets `default_size` (or [`VAR_BUFFER_DEFAULT_SIZE`] if
    /// previously unallocated and `default_size <= 0`).
    pub fn reinit_write(&mut self, default_size: i32) -> VlcResult<()> {
        self.data.clear();
        self.read_pos = 0;

        let needed = if self.data.capacity() == 0 {
            if default_size > 0 {
                default_size as usize
            } else {
                VAR_BUFFER_DEFAULT_SIZE
            }
        } else if default_size > 0 && self.data.capacity() < default_size as usize {
            self.data = Vec::new();
            default_size as usize
        } else {
            0
        };

        if needed > 0 {
            self.data.try_reserve(needed).map_err(|_| VlcError::NoMem)?;
        }
        Ok(())
    }

    /// Appends a single byte (`uint8_t`).
    pub fn add8(&mut self, byte: u8) {
        if self.data.len() >= self.data.capacity() {
            self.data.reserve(VAR_BUFFER_GROW_STEP);
        }
        self.data.push(byte);
    }

    /// Appends a little-endian 16-bit unsigned integer (`uint16_t`).
    pub fn add16(&mut self, word: u16) {
        self.add8((word & 0xff) as u8);
        self.add8(((word >> 8) & 0xff) as u8);
    }

    /// Appends a little-endian 32-bit unsigned integer (`uint32_t`).
    pub fn add32(&mut self, dword: u32) {
        self.add16((dword & 0xffff) as u16);
        self.add16(((dword >> 16) & 0xffff) as u16);
    }

    /// Appends a little-endian 64-bit unsigned integer (`uint64_t`).
    pub fn add64(&mut self, long: u64) {
        self.add32((long & 0xffff_ffff) as u32);
        self.add32(((long >> 32) & 0xffff_ffff) as u32);
    }

    /// Appends a raw byte slice (`var_buffer_addmemory`).
    pub fn add_memory(&mut self, mem: &[u8]) {
        if self.data.len().saturating_add(mem.len()) >= self.data.capacity() {
            self.data
                .reserve(mem.len().saturating_add(VAR_BUFFER_GROW_STEP));
        }
        self.data.extend_from_slice(mem);
    }

    /// Appends `s` encoded as NUL-terminated UTF-16LE code units.
    pub fn add_utf16(&mut self, s: &str) {
        for unit in s.encode_utf16() {
            self.add16(unit);
        }
        self.add16(0);
    }

    /// Appends an optional string encoded as NUL-terminated UTF-16LE.
    ///
    /// Matches upstream `var_buffer_addUTF16`: when `None` is supplied, only the
    /// trailing `0x0000` NUL code unit is written and an error is returned.
    pub fn add_utf16_opt(&mut self, s: Option<&str>) -> VlcResult<()> {
        match s {
            Some(text) => {
                self.add_utf16(text);
                Ok(())
            }
            None => {
                self.add16(0);
                Err(VlcError::InvalidArg("UTF-16 conversion failed: null string".into()))
            }
        }
    }

    /// Releases the underlying buffer storage and resets cursor state.
    pub fn free(&mut self) {
        self.data = Vec::new();
        self.read_pos = 0;
    }

    /// Initializes the buffer for reading from `data` starting at offset `0`.
    pub fn init_read(&mut self, data: &[u8]) {
        self.data.clear();
        self.data.extend_from_slice(data);
        self.read_pos = 0;
    }

    /// Rewinds the read cursor back to offset `0`.
    pub fn rewind(&mut self) {
        self.read_pos = 0;
    }

    /// Reads one byte, returning `0` if the read cursor is at or past the end.
    pub fn get8(&mut self) -> u8 {
        if self.read_pos >= self.data.len() {
            return 0;
        }
        let byte = self.data[self.read_pos];
        self.read_pos += 1;
        byte
    }

    /// Reads a little-endian 16-bit unsigned integer (zero-padded on EOF).
    pub fn get16(&mut self) -> u16 {
        let b1 = self.get8() as u16;
        let b2 = self.get8() as u16;
        b1 | (b2 << 8)
    }

    /// Reads a little-endian 32-bit unsigned integer (zero-padded on EOF).
    pub fn get32(&mut self) -> u32 {
        let w1 = self.get16() as u32;
        let w2 = self.get16() as u32;
        w1 | (w2 << 16)
    }

    /// Reads a little-endian 64-bit unsigned integer (zero-padded on EOF).
    pub fn get64(&mut self) -> u64 {
        let dw1 = self.get32() as u64;
        let dw2 = self.get32() as u64;
        dw1 | (dw2 << 32)
    }

    /// Reads up to `len` bytes into `dst` (or skips `len` bytes if `dst` is `None`),
    /// returning the number of bytes actually copied/skipped.
    pub fn get_memory(&mut self, dst: Option<&mut [u8]>, len: i64) -> usize {
        if len <= 0 {
            return 0;
        }
        let available = self.remain();
        let req = (len as u64).min(available as u64) as usize;
        let copied = match dst {
            Some(out) => {
                let n = req.min(out.len());
                if n > 0 {
                    out[..n].copy_from_slice(&self.data[self.read_pos..self.read_pos + n]);
                }
                n
            }
            None => req,
        };
        self.read_pos += copied;
        copied
    }

    /// Convenience helper to read up to `dst.len()` bytes into `dst`.
    pub fn read_bytes(&mut self, dst: &mut [u8]) -> usize {
        let len = dst.len() as i64;
        self.get_memory(Some(dst), len)
    }

    /// Convenience helper to skip up to `len` unread bytes.
    pub fn skip(&mut self, len: usize) -> usize {
        self.get_memory(None, len as i64)
    }

    /// Returns `true` when all bytes have been consumed (`read_pos >= len`).
    pub fn read_empty(&self) -> bool {
        self.read_pos >= self.data.len()
    }

    /// Reads a 16-byte ASF/Microsoft GUID (`vlc_guid_t`) in standard mixed-endian layout.
    pub fn get_guid(&mut self) -> VlcGuid {
        let data1 = self.get32();
        let data2 = self.get16();
        let data3 = self.get16();
        let mut data4 = [0u8; 8];
        for b in &mut data4 {
            *b = self.get8();
        }
        VlcGuid {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Returns the number of unread bytes remaining in the buffer.
    pub fn remain(&self) -> usize {
        if self.read_empty() {
            0
        } else {
            self.data.len() - self.read_pos
        }
    }

    /// Returns the underlying written/readable slice.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    /// Consumes the buffer and returns its underlying byte vector.
    pub fn into_vec(self) -> Vec<u8> {
        self.data
    }

    /// Returns the total byte length (`i_data` in write mode, `i_size` in read mode).
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Returns `true` if the buffer contains zero bytes.
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns the allocated capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.data.capacity()
    }

    /// Returns the current read offset.
    pub fn read_pos(&self) -> usize {
        self.read_pos
    }
}

/// Initializes `buf` for writing (`var_buffer_initwrite`).
pub fn var_buffer_initwrite(buf: &mut VarBuffer, default_size: i32) -> VlcResult<()> {
    buf.init_write(default_size)
}

/// Reinitializes `buf` for writing (`var_buffer_reinitwrite`).
pub fn var_buffer_reinitwrite(buf: &mut VarBuffer, default_size: i32) -> VlcResult<()> {
    buf.reinit_write(default_size)
}

/// Appends an 8-bit unsigned integer (`var_buffer_add8`).
pub fn var_buffer_add8(buf: &mut VarBuffer, byte: u8) {
    buf.add8(byte);
}

/// Appends a little-endian 16-bit unsigned integer (`var_buffer_add16`).
pub fn var_buffer_add16(buf: &mut VarBuffer, word: u16) {
    buf.add16(word);
}

/// Appends a little-endian 32-bit unsigned integer (`var_buffer_add32`).
pub fn var_buffer_add32(buf: &mut VarBuffer, dword: u32) {
    buf.add32(dword);
}

/// Appends a little-endian 64-bit unsigned integer (`var_buffer_add64`).
pub fn var_buffer_add64(buf: &mut VarBuffer, long: u64) {
    buf.add64(long);
}

/// Appends raw bytes (`var_buffer_addmemory`).
pub fn var_buffer_addmemory(buf: &mut VarBuffer, mem: &[u8]) {
    buf.add_memory(mem);
}

/// Appends NUL-terminated UTF-16LE string data (`var_buffer_addUTF16`).
pub fn var_buffer_add_utf16(buf: &mut VarBuffer, s: Option<&str>) -> VlcResult<()> {
    buf.add_utf16_opt(s)
}

/// Frees buffer contents (`var_buffer_free`).
pub fn var_buffer_free(buf: &mut VarBuffer) {
    buf.free();
}

/// Initializes `buf` for reading (`var_buffer_initread`).
pub fn var_buffer_initread(buf: &mut VarBuffer, data: &[u8]) {
    buf.init_read(data);
}

/// Reads an 8-bit unsigned integer (`var_buffer_get8`).
pub fn var_buffer_get8(buf: &mut VarBuffer) -> u8 {
    buf.get8()
}

/// Reads a little-endian 16-bit unsigned integer (`var_buffer_get16`).
pub fn var_buffer_get16(buf: &mut VarBuffer) -> u16 {
    buf.get16()
}

/// Reads a little-endian 32-bit unsigned integer (`var_buffer_get32`).
pub fn var_buffer_get32(buf: &mut VarBuffer) -> u32 {
    buf.get32()
}

/// Reads a little-endian 64-bit unsigned integer (`var_buffer_get64`).
pub fn var_buffer_get64(buf: &mut VarBuffer) -> u64 {
    buf.get64()
}

/// Reads or skips `len` bytes (`var_buffer_getmemory`).
pub fn var_buffer_getmemory(buf: &mut VarBuffer, mem: Option<&mut [u8]>, len: i64) -> usize {
    buf.get_memory(mem, len)
}

/// Returns `true` when the read buffer is exhausted (`var_buffer_readempty`).
pub fn var_buffer_readempty(buf: &VarBuffer) -> bool {
    buf.read_empty()
}

/// Reads a GUID into `guid` (`var_buffer_getguid`).
pub fn var_buffer_getguid(buf: &mut VarBuffer, guid: &mut VlcGuid) {
    *guid = buf.get_guid();
}

/// Returns remaining unread byte count (`var_buffer_remain`).
pub fn var_buffer_remain(buf: &VarBuffer) -> usize {
    buf.remain()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_little_endian_primitives() {
        let mut buf = VarBuffer::new();
        var_buffer_initwrite(&mut buf, 0).expect("init_write failed");
        assert!(buf.capacity() >= VAR_BUFFER_DEFAULT_SIZE);
        assert_eq!(buf.len(), 0);

        var_buffer_add8(&mut buf, 0xAB);
        var_buffer_add16(&mut buf, 0x1234);
        var_buffer_add32(&mut buf, 0x89AB_CDEF);
        var_buffer_add64(&mut buf, 0x0123_4567_89AB_CDEF);
        var_buffer_addmemory(&mut buf, b"MMS!");

        let expected = [
            0xAB, 0x34, 0x12, 0xEF, 0xCD, 0xAB, 0x89, 0xEF, 0xCD, 0xAB, 0x89, 0x67, 0x45, 0x23,
            0x01, b'M', b'M', b'S', b'!',
        ];
        assert_eq!(buf.as_slice(), &expected);

        let raw = buf.as_slice().to_vec();
        var_buffer_initread(&mut buf, &raw);
        assert_eq!(var_buffer_remain(&buf), expected.len());
        assert!(!var_buffer_readempty(&buf));

        assert_eq!(var_buffer_get8(&mut buf), 0xAB);
        assert_eq!(var_buffer_get16(&mut buf), 0x1234);
        assert_eq!(var_buffer_get32(&mut buf), 0x89AB_CDEF);
        assert_eq!(var_buffer_get64(&mut buf), 0x0123_4567_89AB_CDEF);

        let mut tag = [0u8; 4];
        assert_eq!(var_buffer_getmemory(&mut buf, Some(&mut tag), 4), 4);
        assert_eq!(&tag, b"MMS!");
        assert_eq!(var_buffer_remain(&buf), 0);
        assert!(var_buffer_readempty(&buf));

        // Reading past EOF returns 0 without panicking.
        assert_eq!(var_buffer_get8(&mut buf), 0);
        assert_eq!(var_buffer_get32(&mut buf), 0);
    }

    #[test]
    fn utf16_encoding_and_null_handling() {
        let mut buf = VarBuffer::new();
        var_buffer_initwrite(&mut buf, 16).unwrap();

        var_buffer_add_utf16(&mut buf, Some("AB")).unwrap();
        // 'A' (0x0041 LE), 'B' (0x0042 LE), NUL (0x0000)
        assert_eq!(buf.as_slice(), &[0x41, 0x00, 0x42, 0x00, 0x00, 0x00]);

        var_buffer_reinitwrite(&mut buf, 8).unwrap();
        assert_eq!(buf.len(), 0);
        // Existing capacity (16) should be preserved since 8 <= 16.
        assert!(buf.capacity() >= 16);

        let err = var_buffer_add_utf16(&mut buf, None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(buf.as_slice(), &[0x00, 0x00]);

        var_buffer_free(&mut buf);
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.capacity(), 0);
    }

    #[test]
    fn guid_parsing_and_skip_memory() {
        // Construct a 16-byte GUID followed by 3 trailing bytes.
        let mut w = VarBuffer::new();
        w.init_write(32).unwrap();
        w.add32(0x75B2_2630);
        w.add16(0x668E);
        w.add16(0x11CF);
        w.add_memory(&[0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
        w.add_memory(&[0x11, 0x22, 0x33]);

        let bytes = w.into_vec();
        let mut r = VarBuffer::from_slice(&bytes);

        let mut guid = VlcGuid::default();
        var_buffer_getguid(&mut r, &mut guid);
        assert_eq!(
            guid,
            VlcGuid::new(
                0x75B2_2630,
                0x668E,
                0x11CF,
                [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C],
            )
        );

        assert_eq!(var_buffer_remain(&r), 3);
        // Negative len copies/skips nothing.
        assert_eq!(var_buffer_getmemory(&mut r, None, -5), 0);
        assert_eq!(var_buffer_remain(&r), 3);
        // None destination skips 2 bytes.
        assert_eq!(var_buffer_getmemory(&mut r, None, 2), 2);
        assert_eq!(var_buffer_remain(&r), 1);
        // Requesting more than remaining clamps to 1 byte.
        let mut out = [0u8; 4];
        assert_eq!(var_buffer_getmemory(&mut r, Some(&mut out), 10), 1);
        assert_eq!(out[0], 0x33);
        assert!(var_buffer_readempty(&r));
    }
}
