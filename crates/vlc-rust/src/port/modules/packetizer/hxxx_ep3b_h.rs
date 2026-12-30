//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_ep3b.h`.
//!
//! Copyright (C) 2014-2015 VLC authors and VideoLAN
//!               2018 VideoLabs
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Provides H.264/H.265 (H.xxx) emulation-prevention-three-byte (`0x00 0x00 0x03`)
//! stripping (`hxxx_ep3b_to_rbsp`) and the `bs_t` forward/position callbacks
//! (`hxxx_bsfw_ep3b_ctx_s`, `hxxx_bsfw_byte_forward_ep3b`,
//! `hxxx_bsfw_byte_pos_ep3b`, `hxxx_bsfw_ep3b_callbacks`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Advances a byte cursor over `count` RBSP bytes within `data`, stripping
/// H.264/H.265 emulation prevention three-byte sequences (`0x00 0x00 0x03`).
///
/// Mirrors `hxxx_ep3b_to_rbsp(const uint8_t *p, const uint8_t *end, unsigned *pi_prev, size_t i_count)`:
/// - Starts from current byte index `pos` (where `pos == data.len()` is `end`)
///   and steps forward one byte at a time before inspecting `*p`.
/// - Tracks consecutive trailing zero bytes in `prev` via
///   `(*prev << 1) | (byte == 0)`.
/// - When `byte == 0x03`, there is at least one following byte (`pos + 1 != data.len()`),
///   and `(*prev & 0x06) == 0x06` (two preceding `0x00` bytes), skips the `0x03`
///   byte and resets `*prev` to `u32::from(data[next_pos] == 0)`.
pub fn hxxx_ep3b_to_rbsp(
    data: &[u8],
    mut pos: usize,
    prev: &mut u32,
    count: usize,
) -> usize {
    for _ in 0..count {
        pos = pos.saturating_add(1);
        if pos >= data.len() {
            return pos.min(data.len());
        }

        let byte = data[pos];
        *prev = (*prev << 1) | u32::from(byte == 0);

        if byte == 0x03 && (pos + 1) != data.len() {
            // Never escape sequence if no next byte
            if (*prev & 0x06) == 0x06 {
                pos += 1;
                *prev = u32::from(data[pos] == 0);
            }
        }
    }
    pos
}

/// Bitstream forward-callback context for stripping emulation prevention three bytes.
///
/// Mirrors `struct hxxx_bsfw_ep3b_ctx_s`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HxxxBsfwEp3bCtx {
    /// Sliding bitmask tracking recent zero bytes (`i_prev`).
    pub i_prev: u32,
    /// Logical RBSP byte position (`i_bytepos`).
    pub i_bytepos: usize,
}

impl HxxxBsfwEp3bCtx {
    /// Creates a zero-initialized context.
    pub const fn new() -> Self {
        Self {
            i_prev: 0,
            i_bytepos: 0,
        }
    }

    /// Resets the context fields to zero.
    pub fn init(&mut self) {
        self.i_prev = 0;
        self.i_bytepos = 0;
    }
}

/// Initializes an [`HxxxBsfwEp3bCtx`] instance.
///
/// Mirrors `hxxx_bsfw_ep3b_ctx_init`.
pub fn hxxx_bsfw_ep3b_ctx_init(ctx: &mut HxxxBsfwEp3bCtx) {
    ctx.init();
}

/// Safe Rust representation of `bs_t` state paired with [`HxxxBsfwEp3bCtx`].
///
/// - `data` corresponds to `[p_start, p_end)`.
/// - `pos == None` corresponds to `s->p == NULL` prior to initial byte load.
/// - `pos == Some(i)` corresponds to `s->p == s->p_start + i`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ep3bBitStream<'a> {
    pub data: &'a [u8],
    pub pos: Option<usize>,
    pub ctx: HxxxBsfwEp3bCtx,
}

impl<'a> Ep3bBitStream<'a> {
    /// Creates a new unpositioned bitstream cursor over `data`.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            ctx: HxxxBsfwEp3bCtx::new(),
        }
    }

    /// Returns the byte currently pointed to, if positioned within `data`.
    pub fn current_byte(&self) -> Option<u8> {
        self.pos.and_then(|idx| self.data.get(idx).copied())
    }
}

/// Byte-level forward/position callback table mirroring `bs_byte_callbacks_t`.
#[derive(Debug, Clone, Copy)]
pub struct BsByteCallbacks<S> {
    pub pf_byte_forward: fn(&mut S, usize) -> usize,
    pub pf_byte_pos: fn(&S) -> usize,
}

/// Advances `s` by `i_count` logical RBSP bytes, skipping `0x00 0x00 0x03`
/// emulation prevention bytes.
///
/// Mirrors `hxxx_bsfw_byte_forward_ep3b`.
pub fn hxxx_bsfw_byte_forward_ep3b(s: &mut Ep3bBitStream<'_>, i_count: usize) -> usize {
    let Some(pos) = s.pos else {
        s.pos = Some(0);
        s.ctx.i_bytepos = 1;
        return 1;
    };

    if pos >= s.data.len() {
        return 0;
    }

    s.pos = Some(hxxx_ep3b_to_rbsp(s.data, pos, &mut s.ctx.i_prev, i_count));
    s.ctx.i_bytepos = s.ctx.i_bytepos.saturating_add(i_count);
    i_count
}

/// Returns the current logical RBSP byte position tracked in `s.ctx.i_bytepos`.
///
/// Mirrors `hxxx_bsfw_byte_pos_ep3b`.
pub fn hxxx_bsfw_byte_pos_ep3b(s: &Ep3bBitStream<'_>) -> usize {
    s.ctx.i_bytepos
}

/// Returns the `bs_byte_callbacks_t` callback table for EP3B stripping.
///
/// Mirrors `hxxx_bsfw_ep3b_callbacks`.
pub const fn hxxx_bsfw_ep3b_callbacks<'a>() -> BsByteCallbacks<Ep3bBitStream<'a>> {
    BsByteCallbacks {
        pf_byte_forward: hxxx_bsfw_byte_forward_ep3b,
        pf_byte_pos: hxxx_bsfw_byte_pos_ep3b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_emulation_prevention_three_bytes_and_tracks_pos() {
        // NAL header 0x65 followed by 00 00 03 01 00 00 03 00 03 02
        // Expected RBSP bytes: 65, 00, 00, 01, 00, 00, 00, 03, 02
        let nal = [0x65, 0x00, 0x00, 0x03, 0x01, 0x00, 0x00, 0x03, 0x00, 0x03, 0x02];
        let cbs = hxxx_bsfw_ep3b_callbacks();
        let mut bs = Ep3bBitStream::new(&nal);

        assert_eq!((cbs.pf_byte_pos)(&bs), 0);
        assert_eq!((cbs.pf_byte_forward)(&mut bs, 1), 1);
        assert_eq!((cbs.pf_byte_pos)(&bs), 1);

        let mut rbsp = Vec::new();
        while let Some(b) = bs.current_byte() {
            rbsp.push(b);
            assert_eq!((cbs.pf_byte_forward)(&mut bs, 1), 1);
        }

        assert_eq!(rbsp, vec![0x65, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x03, 0x02]);
        assert_eq!((cbs.pf_byte_forward)(&mut bs, 1), 0);
    }

    #[test]
    fn never_strips_trailing_03_without_next_byte() {
        let data = [0x41, 0x00, 0x00, 0x03];
        let mut prev = 0u32;
        let p1 = hxxx_ep3b_to_rbsp(&data, 0, &mut prev, 1);
        assert_eq!(p1, 1);
        let p2 = hxxx_ep3b_to_rbsp(&data, p1, &mut prev, 1);
        assert_eq!(p2, 2);
        let p3 = hxxx_ep3b_to_rbsp(&data, p2, &mut prev, 1);
        assert_eq!(p3, 3);
        assert_eq!(data[p3], 0x03);
        let p4 = hxxx_ep3b_to_rbsp(&data, p3, &mut prev, 1);
        assert_eq!(p4, data.len());
    }

    #[test]
    fn multi_byte_forward_and_empty_buffer_edges() {
        let data = [0x01, 0x00, 0x00, 0x03, 0x02, 0xaa];
        let mut prev = 0u32;
        // Advance 4 RBSP bytes from index 0 -> skips 0x03 at index 3, lands on 0xaa (index 5)
        let pos = hxxx_ep3b_to_rbsp(&data, 0, &mut prev, 4);
        assert_eq!(pos, 5);
        assert_eq!(data[pos], 0xaa);

        let mut empty = Ep3bBitStream::new(&[]);
        assert_eq!(hxxx_bsfw_byte_forward_ep3b(&mut empty, 1), 1);
        assert_eq!(empty.current_byte(), None);
        assert_eq!(hxxx_bsfw_byte_pos_ep3b(&empty), 1);
        assert_eq!(hxxx_bsfw_byte_forward_ep3b(&mut empty, 1), 0);

        let mut ctx = HxxxBsfwEp3bCtx {
            i_prev: 7,
            i_bytepos: 42,
        };
        hxxx_bsfw_ep3b_ctx_init(&mut ctx);
        assert_eq!(ctx, HxxxBsfwEp3bCtx::new());
    }
}
