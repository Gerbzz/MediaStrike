//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/bits.h`.
//!
//! Upstream provenance:
//! - Source: `modules/mux/mpeg/bits.h` (Copyright (C) 2001, 2002 VLC authors and VideoLAN;
//!   Authors: Laurent Aimar, Eric Petit)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides an MSB-first bit-level writer (`BitsBuffer` / `bits_buffer_t`) used by the
//! MPEG muxer modules to pack bitstream headers and descriptors into fixed-capacity byte
//! buffers without overflow.

use crate::prelude::*;

/// Bit-level output buffer (`bits_buffer_t` / `struct bits_buffer_s`).
///
/// Bits are written MSB-first within each byte (`i_mask` starts at `0x80` and shifts
/// right by 1 after each bit, advancing `i_data` and resetting `i_mask` to `0x80` when
/// a byte boundary is crossed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitsBuffer {
    /// Configured capacity of the bit buffer in bytes (`i_size`).
    pub i_size: usize,
    /// Current byte write cursor (`i_data`).
    pub i_data: usize,
    /// Current bit mask within `p_data[i_data]` (`i_mask`, MSB-first `0x80..=0x01`).
    pub i_mask: u8,
    /// Backing byte storage (`p_data`).
    pub p_data: Vec<u8>,
}

/// C-compatible type alias for `BitsBuffer`.
#[allow(non_camel_case_types)]
pub type bits_buffer_t = BitsBuffer;

impl Default for BitsBuffer {
    fn default() -> Self {
        Self {
            i_size: 0,
            i_data: 0,
            i_mask: 0x80,
            p_data: Vec::new(),
        }
    }
}

impl BitsBuffer {
    /// Allocates and initializes a new `BitsBuffer` with capacity `size` bytes.
    pub fn new(size: usize) -> VlcResult<Self> {
        let mut buf = Self::default();
        buf.try_init_write(size, None)?;
        Ok(buf)
    }

    /// Initializes a `BitsBuffer` backed by an existing `Vec<u8>`.
    pub fn from_vec(data: Vec<u8>) -> Self {
        let size = data.len();
        let mut buf = Self {
            i_size: size,
            i_data: 0,
            i_mask: 0x80,
            p_data: data,
        };
        if !buf.p_data.is_empty() {
            buf.p_data[0] = 0;
        }
        buf
    }

    /// Initializes this buffer for writing (`bits_initwrite`).
    ///
    /// If `p_data` is `None`, allocates a zeroed buffer of `i_size` bytes.
    /// If `p_data` is `Some(buf)`, `buf.len()` must be at least `i_size`.
    /// When `i_size > 0`, `p_data[0]` is cleared to `0`.
    pub fn try_init_write(&mut self, i_size: usize, p_data: Option<Vec<u8>>) -> VlcResult<()> {
        let mut storage = match p_data {
            Some(buf) => {
                if buf.len() < i_size {
                    return Err(VlcError::InvalidArg(format!(
                        "buffer length {} is smaller than requested size {}",
                        buf.len(),
                        i_size
                    )));
                }
                buf
            }
            None => {
                let mut buf = Vec::new();
                if buf.try_reserve_exact(i_size).is_err() {
                    return Err(VlcError::NoMem);
                }
                buf.resize(i_size, 0);
                buf
            }
        };

        if i_size > 0 {
            storage[0] = 0;
        }

        self.i_size = i_size;
        self.i_data = 0;
        self.i_mask = 0x80;
        self.p_data = storage;
        Ok(())
    }

    /// Byte-aligns the write cursor (`bits_align`).
    ///
    /// If currently mid-byte (`i_mask != 0x80`) and within `i_size`, resets `i_mask` to
    /// `0x80`, increments `i_data`, and clears the new current byte to `0x00` if still
    /// within bounds.
    pub fn align(&mut self) {
        let limit = self.i_size.min(self.p_data.len());
        if self.i_mask != 0x80 && self.i_data < limit {
            self.i_mask = 0x80;
            self.i_data += 1;
            if self.i_data < limit {
                self.p_data[self.i_data] = 0x00;
            }
        }
    }

    /// Returns `true` if writing `count` bits would exceed `i_size` (`bits_will_overflow`).
    pub fn will_overflow(&self, count: usize) -> bool {
        let limit = self.i_size.min(self.p_data.len());
        if self.i_mask == 0 || self.i_data >= limit {
            return true;
        }
        if count == 0 {
            return false;
        }
        let avail_in_byte = (self.i_mask.trailing_zeros() as usize) + 1;
        if count <= avail_in_byte {
            return false;
        }
        let leftover = count - avail_in_byte;
        let byte_shift = leftover.div_ceil(8);
        self.i_data.saturating_add(byte_shift) >= limit
    }

    /// Writes the lowest `count` bits of `bits` in MSB-first order (`bits_write`).
    ///
    /// If writing `count` bits would overflow the buffer, the buffer is left unchanged.
    pub fn write(&mut self, mut count: usize, bits: u64) {
        if self.will_overflow(count) {
            return;
        }

        while count > 0 {
            count -= 1;
            if self.i_data >= self.p_data.len() {
                return;
            }
            let bit_is_set = if count < 64 {
                ((bits >> count) & 0x01) != 0
            } else {
                false
            };
            if bit_is_set {
                self.p_data[self.i_data] |= self.i_mask;
            } else {
                self.p_data[self.i_data] &= !self.i_mask;
            }
            self.i_mask >>= 1;
            if self.i_mask == 0 {
                self.i_data += 1;
                self.i_mask = 0x80;
            }
        }
    }

    /// Returns a slice of the backing buffer up to `i_size`.
    pub fn as_slice(&self) -> &[u8] {
        let limit = self.i_size.min(self.p_data.len());
        &self.p_data[..limit]
    }

    /// Returns the number of bytes written (including any partially written current byte).
    pub fn bytes_written(&self) -> usize {
        let touched = self.i_data + usize::from(self.i_mask != 0x80);
        touched.min(self.i_size.min(self.p_data.len()))
    }

    /// Returns the current write offset in bits from the start of the buffer.
    pub fn bit_position(&self) -> usize {
        let bit_in_byte = if self.i_mask == 0 {
            8
        } else {
            self.i_mask.leading_zeros() as usize
        };
        self.i_data.saturating_mul(8).saturating_add(bit_in_byte)
    }
}

/// Initializes `p_buffer` for writing `i_size` bytes (`bits_initwrite`).
///
/// Returns `0` on success, or `-1` on invalid arguments / allocation failure.
pub fn bits_initwrite(p_buffer: &mut BitsBuffer, i_size: usize, p_data: Option<Vec<u8>>) -> i32 {
    if p_buffer.try_init_write(i_size, p_data).is_ok() {
        0
    } else {
        -1
    }
}

/// Byte-aligns `p_buffer` (`bits_align`).
pub fn bits_align(p_buffer: &mut BitsBuffer) {
    p_buffer.align();
}

/// Checks whether writing `count` bits into `buff` would overflow (`bits_will_overflow`).
pub fn bits_will_overflow(buff: &BitsBuffer, count: usize) -> bool {
    buff.will_overflow(count)
}

/// Writes `i_count` bits from `i_bits` (MSB-first) into `p_buffer` (`bits_write`).
pub fn bits_write(p_buffer: &mut BitsBuffer, i_count: usize, i_bits: u64) {
    p_buffer.write(i_count, i_bits);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initwrite_allocates_and_clears_first_byte() {
        let mut buf = BitsBuffer::default();
        assert_eq!(bits_initwrite(&mut buf, 4, None), 0);
        assert_eq!(buf.i_size, 4);
        assert_eq!(buf.i_data, 0);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.p_data, vec![0, 0, 0, 0]);

        let provided = vec![0xFF, 0xAA, 0x55];
        assert_eq!(bits_initwrite(&mut buf, 3, Some(provided)), 0);
        assert_eq!(buf.p_data[0], 0x00);
        assert_eq!(buf.p_data[1], 0xAA);

        // Undersized provided buffer fails with -1.
        assert_eq!(bits_initwrite(&mut buf, 5, Some(vec![1, 2])), -1);
    }

    #[test]
    fn write_msb_first_across_byte_boundaries() {
        let mut buf = BitsBuffer::new(4).expect("allocate bit buffer");
        // Write 0b101 (3 bits) -> 0b1010_0000
        bits_write(&mut buf, 3, 0b101);
        assert_eq!(buf.i_data, 0);
        assert_eq!(buf.i_mask, 0x10);
        assert_eq!(buf.bit_position(), 3);

        // Write 0b11001_1010 (9 bits) spanning into byte 1:
        // byte 0 becomes 0b1011_1001 = 0xB9, byte 1 top 4 bits = 0b1010_0000 = 0xA0.
        bits_write(&mut buf, 9, 0b1_1001_1010);
        assert_eq!(buf.i_data, 1);
        assert_eq!(buf.i_mask, 0x08);
        assert_eq!(buf.p_data[0], 0xB9);
        assert_eq!(buf.p_data[1] & 0xF0, 0xA0);
        assert_eq!(buf.bytes_written(), 2);

        // Write 4 bits 0b0101 to finish byte 1 -> 0xA5, advancing i_data to 2, mask 0x80.
        bits_write(&mut buf, 4, 0b0101);
        assert_eq!(buf.i_data, 2);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.p_data[1], 0xA5);
        assert_eq!(buf.bytes_written(), 2);
    }

    #[test]
    fn align_advances_only_when_not_byte_aligned_and_clears_next_byte() {
        let mut buf = BitsBuffer::default();
        assert_eq!(
            bits_initwrite(&mut buf, 3, Some(vec![0xFF, 0xFF, 0xFF])),
            0
        );

        // Already aligned (i_mask == 0x80): no-op.
        bits_align(&mut buf);
        assert_eq!(buf.i_data, 0);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.p_data[1], 0xFF);

        // Write 2 bits, then align: advances to byte 1 and zeroes byte 1.
        bits_write(&mut buf, 2, 0b11);
        assert_eq!(buf.p_data[0], 0xC0);
        bits_align(&mut buf);
        assert_eq!(buf.i_data, 1);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.p_data[1], 0x00);
        assert_eq!(buf.p_data[2], 0xFF);
    }

    #[test]
    fn overflow_detection_and_noop_guard() {
        let mut buf = BitsBuffer::new(2).expect("allocate 2-byte buffer");
        assert!(!bits_will_overflow(&buf, 16));
        assert!(bits_will_overflow(&buf, 17));

        // Attempting to write 17 bits must be a no-op.
        bits_write(&mut buf, 17, 0x1_FFFF);
        assert_eq!(buf.i_data, 0);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.as_slice(), &[0x00, 0x00]);

        // Writing exact capacity (16 bits) succeeds, leaving cursor at i_data == i_size.
        bits_write(&mut buf, 16, 0xBEEF);
        assert_eq!(buf.i_data, 2);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(buf.as_slice(), &[0xBE, 0xEF]);
        assert!(bits_will_overflow(&buf, 1));
        assert!(bits_will_overflow(&buf, 0));

        // Subsequent write is a no-op.
        bits_write(&mut buf, 1, 1);
        assert_eq!(buf.as_slice(), &[0xBE, 0xEF]);
    }

    #[test]
    fn write_clears_preexisting_one_bits_and_handles_64_bits() {
        let mut buf = BitsBuffer::default();
        assert_eq!(bits_initwrite(&mut buf, 8, Some(vec![0xFF; 8])), 0);
        bits_write(&mut buf, 64, 0x0123_4567_89AB_CDEF);
        assert_eq!(buf.i_data, 8);
        assert_eq!(buf.i_mask, 0x80);
        assert_eq!(
            buf.as_slice(),
            &[0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF]
        );
    }
}
