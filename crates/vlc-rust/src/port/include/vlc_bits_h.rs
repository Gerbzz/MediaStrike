//! Bitstream reader/writer helpers ported from `videolan/vlc` (`include/vlc_bits.h`).
//!
//! Copyright (C) 2001, 2002, 2003, 2006, 2015 VLC authors and VideoLAN.
//! Authors: Laurent Aimar, Gildas Bazin, Rafaël Carré.
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) or GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream `videolan/vlc` provenance.

use std::fmt;

use crate::prelude::*;

/// Internal backing slice storage for [`Bs`].
enum BsData<'a> {
    ReadOnly(&'a [u8]),
    ReadWrite(&'a mut [u8]),
}

impl BsData<'_> {
    #[inline]
    fn as_slice(&self) -> &[u8] {
        match self {
            Self::ReadOnly(s) => s,
            Self::ReadWrite(s) => s,
        }
    }

    #[inline]
    fn as_mut_slice(&mut self) -> Option<&mut [u8]> {
        match self {
            Self::ReadOnly(_) => None,
            Self::ReadWrite(s) => Some(s),
        }
    }
}

/// Safe representation of the underlying byte buffer and cursor (`p_start`, `p`, `p_end`)
/// passed to [`BsByteCallbacks`].
pub struct BsBufferState<'a> {
    data: BsData<'a>,
    /// Current byte index (`p - p_start`), or `None` prior to the first refill (`p == NULL`).
    pos: Option<usize>,
}

impl<'a> BsBufferState<'a> {
    /// Returns the immutable view of the backing byte buffer.
    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        self.data.as_slice()
    }

    /// Returns a mutable view of the backing byte buffer when initialized for writing.
    #[inline]
    pub fn as_mut_slice(&mut self) -> Option<&mut [u8]> {
        self.data.as_mut_slice()
    }

    /// Total length of the backing buffer in bytes (`p_end - p_start`).
    #[inline]
    pub fn len(&self) -> usize {
        self.data.as_slice().len()
    }

    /// Returns `true` if the backing buffer has zero bytes.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.as_slice().is_empty()
    }

    /// Returns the current byte cursor (`None` corresponds to `p == NULL` in C).
    #[inline]
    pub fn cursor(&self) -> Option<usize> {
        self.pos
    }

    /// Updates the current byte cursor (`None` corresponds to `p == NULL` in C).
    #[inline]
    pub fn set_cursor(&mut self, cursor: Option<usize>) {
        self.pos = cursor;
    }

    /// Returns `true` when the cursor has reached or passed `p_end` (`p >= p_end`).
    #[inline]
    pub fn is_at_end(&self) -> bool {
        match self.pos {
            Some(p) => p >= self.len(),
            None => false,
        }
    }

    /// Returns the byte currently pointed to by `p`, if `p != NULL && p < p_end`.
    #[inline]
    pub fn current_byte(&self) -> Option<u8> {
        self.pos.and_then(|p| self.data.as_slice().get(p).copied())
    }

    /// Returns a mutable reference to the byte currently pointed to by `p`,
    /// if writable and `p != NULL && p < p_end`.
    #[inline]
    pub fn current_byte_mut(&mut self) -> Option<&mut u8> {
        let p = self.pos?;
        self.data.as_mut_slice().and_then(|s| s.get_mut(p))
    }

    /// Default byte-forward implementation (`bs_impl_bytes_forward`).
    #[inline]
    pub fn default_byte_forward(&mut self, count: usize) -> usize {
        match self.pos {
            None => {
                self.pos = Some(0);
                1
            }
            Some(p) => {
                let len = self.len();
                if p >= len {
                    return 0;
                }
                let step = (len - p).min(count);
                self.pos = Some(p + step);
                step
            }
        }
    }

    /// Default byte-position implementation (`bs_impl_bytes_pos`).
    #[inline]
    pub fn default_byte_pos(&self) -> usize {
        match self.pos {
            Some(p) => {
                if p < self.len() {
                    p + 1
                } else {
                    p
                }
            }
            None => 0,
        }
    }
}

/// Custom byte-forwarding callbacks (`bs_byte_callbacks_t`) for [`Bs`].
///
/// Implementations may carry custom state directly on `self` in place of C's `void *p_priv`.
pub trait BsByteCallbacks {
    /// Advances the byte cursor by up to `count` logical bytes, returning the number
    /// of bytes advanced (or `1` on initial `None -> Some(0)` transition).
    fn byte_forward(&mut self, state: &mut BsBufferState<'_>, count: usize) -> usize;

    /// Returns the 1-based byte count (or end length) used by [`Bs::pos`].
    fn byte_pos(&self, state: &BsBufferState<'_>) -> usize;
}

/// Function-pointer implementation of [`BsByteCallbacks`] mirroring C `bs_byte_callbacks_t`.
#[derive(Copy, Clone)]
pub struct BsByteCallbacksFn {
    pub pf_byte_forward: fn(&mut BsBufferState<'_>, usize) -> usize,
    pub pf_byte_pos: fn(&BsBufferState<'_>) -> usize,
}

/// C-style alias for [`BsByteCallbacksFn`].
pub type bs_byte_callbacks_t = BsByteCallbacksFn;

impl BsByteCallbacks for BsByteCallbacksFn {
    #[inline]
    fn byte_forward(&mut self, state: &mut BsBufferState<'_>, count: usize) -> usize {
        (self.pf_byte_forward)(state, count)
    }

    #[inline]
    fn byte_pos(&self, state: &BsBufferState<'_>) -> usize {
        (self.pf_byte_pos)(state)
    }
}

/// Default byte-forward callback function (`bs_impl_bytes_forward`).
#[inline]
pub fn bs_impl_bytes_forward(state: &mut BsBufferState<'_>, count: usize) -> usize {
    state.default_byte_forward(count)
}

/// Default byte-position callback function (`bs_impl_bytes_pos`).
#[inline]
pub fn bs_impl_bytes_pos(state: &BsBufferState<'_>) -> usize {
    state.default_byte_pos()
}

impl Default for BsByteCallbacksFn {
    fn default() -> Self {
        Self {
            pf_byte_forward: bs_impl_bytes_forward,
            pf_byte_pos: bs_impl_bytes_pos,
        }
    }
}

/// Bitstream reader and writer (`bs_t`).
pub struct Bs<'a> {
    buf: BsBufferState<'a>,
    i_left: u8,
    b_read_only: bool,
    b_error: bool,
    cb: Option<Box<dyn BsByteCallbacks + 'a>>,
}

/// C-style alias for [`Bs`].
pub type bs_t<'a> = Bs<'a>;

impl Default for Bs<'static> {
    fn default() -> Self {
        Self::init(&[])
    }
}

impl fmt::Debug for Bs<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bs")
            .field("len", &self.buf.len())
            .field("cursor", &self.buf.pos)
            .field("i_left", &self.i_left)
            .field("b_read_only", &self.b_read_only)
            .field("b_error", &self.b_error)
            .field("has_custom_cb", &self.cb.is_some())
            .finish()
    }
}

impl<'a> Bs<'a> {
    /// Initializes a read-only bitstream over `data` with custom byte callbacks (`bs_init_custom`).
    #[inline]
    pub fn init_custom<C: BsByteCallbacks + 'a>(data: &'a [u8], cb: C) -> Self {
        Self {
            buf: BsBufferState {
                data: BsData::ReadOnly(data),
                pos: None,
            },
            i_left: 0,
            b_read_only: true,
            b_error: false,
            cb: Some(Box::new(cb)),
        }
    }

    /// Initializes a writable bitstream over `data` with custom byte callbacks.
    #[inline]
    pub fn write_init_custom<C: BsByteCallbacks + 'a>(data: &'a mut [u8], cb: C) -> Self {
        Self {
            buf: BsBufferState {
                data: BsData::ReadWrite(data),
                pos: None,
            },
            i_left: 0,
            b_read_only: false,
            b_error: false,
            cb: Some(Box::new(cb)),
        }
    }

    /// Initializes a read-only bitstream over `data` (`bs_init`).
    #[inline]
    pub fn init(data: &'a [u8]) -> Self {
        Self {
            buf: BsBufferState {
                data: BsData::ReadOnly(data),
                pos: None,
            },
            i_left: 0,
            b_read_only: true,
            b_error: false,
            cb: None,
        }
    }

    /// Initializes a writable bitstream over `data` (`bs_write_init`).
    #[inline]
    pub fn write_init(data: &'a mut [u8]) -> Self {
        Self {
            buf: BsBufferState {
                data: BsData::ReadWrite(data),
                pos: None,
            },
            i_left: 0,
            b_read_only: false,
            b_error: false,
            cb: None,
        }
    }

    #[inline]
    fn byte_forward(&mut self, count: usize) -> usize {
        match self.cb.as_deref_mut() {
            Some(cb) => cb.byte_forward(&mut self.buf, count),
            None => self.buf.default_byte_forward(count),
        }
    }

    #[inline]
    fn byte_pos(&self) -> usize {
        match self.cb.as_deref() {
            Some(cb) => cb.byte_pos(&self.buf),
            None => self.buf.default_byte_pos(),
        }
    }

    /// Returns the number of unread/unwritten bits remaining in the current byte (`i_left`).
    #[inline]
    pub fn bits_left(&self) -> u8 {
        self.i_left
    }

    /// Returns `true` if this bitstream was initialized as read-only (`b_read_only`).
    #[inline]
    pub fn is_read_only(&self) -> bool {
        self.b_read_only
    }

    /// Returns an immutable view of the underlying buffer state.
    #[inline]
    pub fn buffer_state(&self) -> &BsBufferState<'a> {
        &self.buf
    }

    /// Returns a mutable view of the underlying buffer state.
    #[inline]
    pub fn buffer_state_mut(&mut self) -> &mut BsBufferState<'a> {
        &mut self.buf
    }

    /// Returns the underlying byte slice.
    #[inline]
    pub fn data(&self) -> &[u8] {
        self.buf.as_slice()
    }

    /// Refills the bit buffer to the next byte when `i_left == 0` (`bs_refill`).
    ///
    /// Returns:
    /// - `0` when bits are available (`i_left > 0`)
    /// - `1` at normal end-of-buffer
    /// - `-1` if advancing one byte did not succeed
    #[inline]
    pub fn refill(&mut self) -> i32 {
        if self.i_left == 0 {
            if self.byte_forward(1) != 1 {
                return -1;
            }
            if matches!(self.buf.pos, Some(p) if p < self.buf.len()) {
                self.i_left = 8;
            }
        }
        if self.i_left > 0 { 0 } else { 1 }
    }

    /// Returns `true` if an error occurred during a prior read, write, or skip (`bs_error`).
    #[inline]
    pub fn error(&self) -> bool {
        self.b_error
    }

    /// Returns `true` if the bitstream has reached end-of-buffer (`bs_eof`).
    #[inline]
    pub fn eof(&mut self) -> bool {
        self.refill() != 0
    }

    /// Returns the current bit position from the start of the stream (`bs_pos`).
    #[inline]
    pub fn pos(&self) -> usize {
        8usize
            .saturating_mul(self.byte_pos())
            .saturating_sub(self.i_left as usize)
    }

    /// Skips `count` bits forward, setting `b_error` on underflow/EOF (`bs_skip`).
    #[inline]
    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }

        if self.refill() != 0 {
            self.b_error = true;
            return;
        }

        if count > self.i_left as usize {
            count -= self.i_left as usize;
            self.i_left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.byte_forward(bytes) != bytes {
                self.b_error = true;
                return;
            }
            count %= 8;
            if count > 0 {
                if self.refill() == 0 {
                    self.i_left = 8 - count as u8;
                } else {
                    self.b_error = true;
                }
            }
        } else {
            self.i_left -= count as u8;
        }
    }

    /// Reads `count` bits (big-endian bit order) as a `u32` (`bs_read`).
    ///
    /// Matches upstream `vlc_bits.h`: if `count > 32`, reads the first 32 bits
    /// and skips the remaining `count - 32` bits.
    #[inline]
    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.b_error = true;
                break;
            }

            let cur = self.buf.current_byte().unwrap_or(0) as u32;
            if self.i_left > count {
                let mask = ((1u64 << count) - 1) as u32;
                let shr = self.i_left - count;
                /* more in the buffer than requested */
                result |= (cur >> shr) & mask;
                self.i_left -= count;
                break;
            } else {
                let mask = ((1u64 << self.i_left) - 1) as u32;
                let shr = count - self.i_left;
                /* less in the buffer than requested */
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= (cur & mask) << shr;
                }
                count -= self.i_left;
                self.i_left = 0;
            }
        }

        if drop > 0 {
            self.skip(drop as usize);
        }

        result
    }

    /// Reads a single bit (`0` or `1`), returning `0` and setting `b_error` at EOF (`bs_read1`).
    #[inline]
    pub fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.b_error = true;
            return 0;
        }
        self.i_left -= 1;
        let cur = self.buf.current_byte().unwrap_or(0);
        ((cur >> self.i_left) & 0x01) as u32
    }

    /// Writes `count` bits from `bits` (MSB-first) into a writable bitstream (`bs_write`).
    ///
    /// Does nothing if the stream is read-only. Sets `b_error` on EOF.
    #[inline]
    pub fn write(&mut self, mut count: u8, bits: u32) {
        if self.b_read_only {
            return;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.b_error = true;
                break;
            }

            count -= 1;
            let bit = (bits.checked_shr(count as u32).unwrap_or(0) & 0x01) != 0;
            let mask = 1u8 << (self.i_left - 1);

            if let Some(byte) = self.buf.current_byte_mut() {
                if bit {
                    *byte |= mask;
                } else {
                    *byte &= !mask;
                }
            } else {
                self.b_error = true;
                break;
            }
            self.i_left -= 1;
        }
    }

    /// Returns `true` when the bit cursor is on a byte boundary (`bs_aligned`).
    #[inline]
    pub fn aligned(&self) -> bool {
        self.i_left % 8 == 0
    }

    /// Advances to the next byte boundary if not currently byte-aligned (`bs_align`).
    #[inline]
    pub fn align(&mut self) {
        if self.i_left % 8 != 0 {
            self.i_left = 0;
        }
    }

    /// Pads the remaining bits in the current byte with `0` (if `v == 0`) or `1` (if `v != 0`)
    /// when writable and unaligned (`bs_write_align`).
    #[inline]
    pub fn write_align(&mut self, v: u8) {
        if !self.b_read_only && (self.i_left % 8) != 0 {
            self.write(self.i_left, if v != 0 { 0xFF } else { 0 });
        }
    }

    /// Pads the remaining bits in the current byte with `0` (`bs_align_0`).
    #[inline]
    pub fn align_0(&mut self) {
        self.write_align(0);
    }

    /// Pads the remaining bits in the current byte with `1` (`bs_align_1`).
    #[inline]
    pub fn align_1(&mut self) {
        self.write_align(1);
    }

    /// Reads an unsigned Exp-Golomb coded integer (`bs_read_ue`).
    #[inline]
    pub fn read_ue(&mut self) -> u32 {
        let mut i: u32 = 0;

        while !self.b_error
            && self.read1() == 0
            && matches!(self.buf.pos, Some(p) if p < self.buf.len())
            && i < 31
        {
            i += 1;
        }

        ((1u32 << i) - 1).wrapping_add(self.read(i as u8))
    }

    /// Reads a signed Exp-Golomb coded integer (`bs_read_se`).
    #[inline]
    pub fn read_se(&mut self) -> i32 {
        let val = self.read_ue();

        if (val & 0x01) != 0 {
            (val.wrapping_add(1) / 2) as i32
        } else {
            -((val / 2) as i32)
        }
    }
}

/// Initializes a read-only bitstream over `data` (`bs_init`).
#[inline]
pub fn bs_init<'a>(data: &'a [u8]) -> Bs<'a> {
    Bs::init(data)
}

/// Initializes a writable bitstream over `data` (`bs_write_init`).
#[inline]
pub fn bs_write_init<'a>(data: &'a mut [u8]) -> Bs<'a> {
    Bs::write_init(data)
}

/// Initializes a read-only bitstream with custom byte callbacks (`bs_init_custom`).
#[inline]
pub fn bs_init_custom<'a, C: BsByteCallbacks + 'a>(data: &'a [u8], cb: C) -> Bs<'a> {
    Bs::init_custom(data, cb)
}

/// Refills the bit buffer (`bs_refill`).
#[inline]
pub fn bs_refill(s: &mut Bs<'_>) -> i32 {
    s.refill()
}

/// Returns `true` if an error occurred on `s` (`bs_error`).
#[inline]
pub fn bs_error(s: &Bs<'_>) -> bool {
    s.error()
}

/// Returns `true` if `s` is at end-of-stream (`bs_eof`).
#[inline]
pub fn bs_eof(s: &mut Bs<'_>) -> bool {
    s.eof()
}

/// Returns the current bit offset in `s` (`bs_pos`).
#[inline]
pub fn bs_pos(s: &Bs<'_>) -> usize {
    s.pos()
}

/// Skips `count` bits in `s` (`bs_skip`).
#[inline]
pub fn bs_skip(s: &mut Bs<'_>, count: usize) {
    s.skip(count);
}

/// Reads `count` bits from `s` (`bs_read`).
#[inline]
pub fn bs_read(s: &mut Bs<'_>, count: u8) -> u32 {
    s.read(count)
}

/// Reads 1 bit from `s` (`bs_read1`).
#[inline]
pub fn bs_read1(s: &mut Bs<'_>) -> u32 {
    s.read1()
}

/// Writes `count` bits to `s` (`bs_write`).
#[inline]
pub fn bs_write(s: &mut Bs<'_>, count: u8, bits: u32) {
    s.write(count, bits);
}

/// Returns `true` when `s` is byte-aligned (`bs_aligned`).
#[inline]
pub fn bs_aligned(s: &Bs<'_>) -> bool {
    s.aligned()
}

/// Aligns `s` to the next byte boundary (`bs_align`).
#[inline]
pub fn bs_align(s: &mut Bs<'_>) {
    s.align();
}

/// Pads `s` to the next byte boundary with `0` or `1` (`bs_write_align`).
#[inline]
pub fn bs_write_align(s: &mut Bs<'_>, v: u8) {
    s.write_align(v);
}

/// Pads `s` to the next byte boundary with `0` bits (`bs_align_0`).
#[inline]
pub fn bs_align_0(s: &mut Bs<'_>) {
    s.align_0();
}

/// Pads `s` to the next byte boundary with `1` bits (`bs_align_1`).
#[inline]
pub fn bs_align_1(s: &mut Bs<'_>) {
    s.align_1();
}

/// Reads an unsigned Exp-Golomb code from `s` (`bs_read_ue`).
#[inline]
pub fn bs_read_ue(s: &mut Bs<'_>) -> u32 {
    s.read_ue()
}

/// Reads a signed Exp-Golomb code from `s` (`bs_read_se`).
#[inline]
pub fn bs_read_se(s: &mut Bs<'_>) -> i32 {
    s.read_se()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_bits_skip_align_and_eof() {
        let data = [0b1011_0010u8, 0b0100_1111u8, 0xAAu8];
        let mut s = bs_init(&data);

        assert_eq!(bs_pos(&s), 0);
        assert!(bs_aligned(&s));
        assert!(!bs_eof(&mut s));

        assert_eq!(bs_read1(&mut s), 1);
        assert_eq!(bs_read(&mut s, 3), 0b011);
        assert_eq!(bs_pos(&s), 4);
        assert!(!bs_aligned(&s));

        // Cross byte boundary: 4 bits from byte 0 (0010) + 4 bits from byte 1 (0100)
        assert_eq!(bs_read(&mut s, 8), 0b0010_0100);
        assert_eq!(bs_pos(&s), 12);

        bs_align(&mut s);
        assert_eq!(bs_pos(&s), 16);
        assert!(bs_aligned(&s));

        bs_skip(&mut s, 4);
        assert_eq!(bs_read(&mut s, 4), 0xA);
        assert_eq!(bs_pos(&s), 24);
        assert!(!bs_error(&s));
        assert!(bs_eof(&mut s));

        // Reading past EOF flags an error and returns 0.
        assert_eq!(bs_read1(&mut s), 0);
        assert!(bs_error(&s));
    }

    #[test]
    fn read_over_32_bits_and_empty_buffer() {
        let data = [0x12u8, 0x34, 0x56, 0x78, 0x9A];
        let mut s = bs_init(&data);
        // Reads first 32 bits and skips remaining 8 bits.
        assert_eq!(bs_read(&mut s, 40), 0x1234_5678);
        assert_eq!(bs_pos(&s), 40);
        assert!(!bs_error(&s));
        assert!(bs_eof(&mut s));

        let mut empty = bs_init(&[]);
        assert!(bs_eof(&mut empty));
        assert_eq!(bs_pos(&empty), 0);
        assert_eq!(bs_read(&mut empty, 1), 0);
        assert!(bs_error(&empty));
    }

    #[test]
    fn write_bits_and_alignments() {
        let mut buf = [0xFFu8; 3];
        let mut s = bs_write_init(&mut buf);

        bs_write(&mut s, 3, 0b101);
        bs_align_0(&mut s);
        bs_write(&mut s, 4, 0b1100);
        bs_align_1(&mut s);
        bs_write(&mut s, 8, 0x5A);

        assert!(!bs_error(&s));
        assert_eq!(bs_pos(&s), 24);
        assert!(bs_eof(&mut s));
        assert_eq!(s.data(), &[0b1010_0000, 0b1100_1111, 0x5A]);
        drop(s);
        assert_eq!(buf, [0b1010_0000, 0b1100_1111, 0x5A]);
    }

    #[test]
    fn default_fn_callbacks_read_and_pos() {
        let data = [0xABu8, 0xCDu8];
        let mut s = bs_init_custom(&data, BsByteCallbacksFn::default());
        assert_eq!(bs_pos(&s), 0);
        assert_eq!(bs_read(&mut s, 12), 0xABC);
        assert_eq!(bs_pos(&s), 12);
        assert_eq!(bs_read(&mut s, 4), 0xD);
        assert_eq!(bs_pos(&s), 16);
        assert!(!bs_error(&s));
        assert!(bs_eof(&mut s));
    }

    #[test]
    fn exp_golomb_unsigned_and_signed() {
        // ue:
        // 1        -> 0
        // 010      -> 1
        // 011      -> 2
        // 00100    -> 3
        // 00101    -> 4
        // Concatenated: 1 010 011 00100 00101 = 1010_0110 0100_0010 1(000_0000)
        let data = [0b1010_0110u8, 0b0100_0010u8, 0b1000_0000u8];
        let mut s = bs_init(&data);
        assert_eq!(bs_read_ue(&mut s), 0);
        assert_eq!(bs_read_ue(&mut s), 1);
        assert_eq!(bs_read_ue(&mut s), 2);
        assert_eq!(bs_read_ue(&mut s), 3);
        assert_eq!(bs_read_ue(&mut s), 4);
        assert!(!bs_error(&s));

        // se uses the same codes: 0->0, 1->1, 2->-1, 3->2, 4->-2
        let mut s2 = bs_init(&data);
        assert_eq!(bs_read_se(&mut s2), 0);
        assert_eq!(bs_read_se(&mut s2), 1);
        assert_eq!(bs_read_se(&mut s2), -1);
        assert_eq!(bs_read_se(&mut s2), 2);
        assert_eq!(bs_read_se(&mut s2), -2);
        assert!(!bs_error(&s2));
    }

    #[test]
    fn custom_byte_callbacks_skip_emulation_prevention() {
        struct AnnexBCallbacks {
            zeros: u8,
            logical_bytes: usize,
        }

        impl BsByteCallbacks for AnnexBCallbacks {
            fn byte_forward(&mut self, state: &mut BsBufferState<'_>, count: usize) -> usize {
                let len = state.len();
                let mut forwarded = 0;

                if state.cursor().is_none() {
                    state.set_cursor(Some(0));
                    if let Some(&b) = state.as_slice().first() {
                        self.zeros = u8::from(b == 0);
                    }
                    self.logical_bytes += 1;
                    return 1;
                }

                let mut pos = state.cursor().unwrap_or(len);
                while forwarded < count && pos < len {
                    pos += 1;
                    if pos < len {
                        let b = state.as_slice()[pos];
                        if self.zeros >= 2 && b == 0x03 {
                            self.zeros = 0;
                            continue;
                        }
                        self.zeros = if b == 0 { self.zeros.saturating_add(1) } else { 0 };
                    }
                    forwarded += 1;
                    self.logical_bytes += 1;
                }
                state.set_cursor(Some(pos));
                forwarded
            }

            fn byte_pos(&self, state: &BsBufferState<'_>) -> usize {
                if state.cursor().is_none() {
                    0
                } else if state.is_at_end() {
                    self.logical_bytes.saturating_sub(1)
                } else {
                    self.logical_bytes
                }
            }
        }

        // 0x00 0x00 0x03 0x01 -> logical stream 0x00 0x00 0x01
        let data = [0x00u8, 0x00, 0x03, 0x01];
        let cb = AnnexBCallbacks {
            zeros: 0,
            logical_bytes: 0,
        };
        let mut s = bs_init_custom(&data, cb);

        assert_eq!(bs_read(&mut s, 24), 0x000001);
        assert_eq!(bs_pos(&s), 24);
        assert!(bs_eof(&mut s));
    }
}
