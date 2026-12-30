//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/lzokay.cpp` (and `lzokay.hpp`).
//!
//! Upstream provenance:
//! - VideoLAN VLC: `modules/demux/mkv/lzokay.cpp` (LGPL-2.1-or-later / GPL-2.0-or-later)
//! - Original implementation: `lzokay` by Jack Andersen, Copyright (c) 2018 (SPDX-License-Identifier: MIT)
//!   Based on Linux kernel `Documentation/lzo.txt`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Maximum number of consecutive zero-length extension bytes before overflow.
pub const MAX_255_COUNT: usize = usize::MAX / 255 - 2;

/// LZO M1 instruction marker (`0x00`).
pub const M1_MARKER: u32 = 0x00;

/// LZO M2 instruction marker (`0x40`).
pub const M2_MARKER: u32 = 0x40;

/// LZO M3 instruction marker (`0x20`).
pub const M3_MARKER: u32 = 0x20;

/// LZO M4 instruction marker (`0x10`).
pub const M4_MARKER: u32 = 0x10;

/// Result codes returned by [`decompress`], matching `lzokay::EResult`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum EResult {
    LookbehindOverrun = -4,
    OutputOverrun = -3,
    InputOverrun = -2,
    Error = -1,
    Success = 0,
    InputNotConsumed = 1,
}

impl EResult {
    /// Returns `true` when decompression succeeded with all input consumed.
    #[inline]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Success)
    }
}

impl fmt::Display for EResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LookbehindOverrun => write!(f, "lzokay: lookbehind overrun"),
            Self::OutputOverrun => write!(f, "lzokay: output overrun"),
            Self::InputOverrun => write!(f, "lzokay: input overrun"),
            Self::Error => write!(f, "lzokay: decompression error"),
            Self::Success => write!(f, "lzokay: success"),
            Self::InputNotConsumed => write!(f, "lzokay: input not consumed"),
        }
    }
}

impl std::error::Error for EResult {}

impl From<EResult> for VlcError {
    fn from(err: EResult) -> Self {
        match err {
            EResult::LookbehindOverrun
            | EResult::OutputOverrun
            | EResult::InputOverrun
            | EResult::Error => VlcError::Generic(err.to_string()),
            EResult::Success | EResult::InputNotConsumed => VlcError::Generic(err.to_string()),
        }
    }
}

#[inline]
fn get_le16(src: &[u8]) -> u16 {
    u16::from_le_bytes([src[0], src[1]])
}

#[inline]
fn consume_zero_byte_length(src: &[u8], inp: &mut usize) -> Result<usize, EResult> {
    let old_inp = *inp;
    let inp_end = src.len();
    while *inp < inp_end && src[*inp] == 0 {
        *inp += 1;
    }
    if *inp >= inp_end {
        return Err(EResult::InputOverrun);
    }
    let offset = *inp - old_inp;
    if offset > MAX_255_COUNT {
        return Err(EResult::Error);
    }
    Ok(offset)
}

/// Decompresses an LZO1X-compressed buffer `src` into `dst`.
///
/// Always updates `dst_size` to the number of bytes written into `dst`,
/// including when an error or overrun status is returned.
pub fn decompress(src: &[u8], dst: &mut [u8], dst_size: &mut usize) -> EResult {
    let src_size = src.len();
    *dst_size = dst.len();

    if src_size < 3 {
        *dst_size = 0;
        return EResult::InputOverrun;
    }

    let mut inp: usize = 0;
    let inp_end: usize = src_size;
    let mut outp: usize = 0;
    let outp_end: usize = dst.len();
    let mut lblen: usize = 0;
    let mut state: usize = 0;
    let mut nstate: usize;

    macro_rules! needs_in {
        ($count:expr) => {
            if inp_end - inp < ($count) {
                *dst_size = outp;
                return EResult::InputOverrun;
            }
        };
    }

    macro_rules! needs_out {
        ($count:expr) => {
            if outp_end - outp < ($count) {
                *dst_size = outp;
                return EResult::OutputOverrun;
            }
        };
    }

    /* First byte encoding */
    if src[inp] >= 22 {
        /* 22..255 : copy literal string
         *           length = (byte - 17) = 4..238
         *           state = 4 [ don't copy extra literals ]
         *           skip byte
         */
        let len = usize::from(src[inp] - 17);
        inp += 1;
        needs_in!(len);
        needs_out!(len);
        dst[outp..outp + len].copy_from_slice(&src[inp..inp + len]);
        outp += len;
        inp += len;
        state = 4;
    } else if src[inp] >= 18 {
        /* 18..21 : copy 0..3 literals
         *          state = (byte - 17) = 0..3  [ copy <state> literals ]
         *          skip byte
         */
        nstate = usize::from(src[inp] - 17);
        inp += 1;
        state = nstate;
        needs_in!(nstate);
        needs_out!(nstate);
        dst[outp..outp + nstate].copy_from_slice(&src[inp..inp + nstate]);
        outp += nstate;
        inp += nstate;
    }
    /* 0..17 : follow regular instruction encoding, see below. It is worth
     *         noting that codes 16 and 17 will represent a block copy from
     *         the dictionary which is empty, and that they will always be
     *         invalid at this place.
     */

    loop {
        needs_in!(1);
        let inst = src[inp];
        inp += 1;

        let mut lbcur: usize;

        if (inst & 0xC0) != 0 {
            /* [M2]
             * 1 L L D D D S S  (128..255)
             *   Copy 5-8 bytes from block within 2kB distance
             *   state = S (copy S literals after this block)
             *   length = 5 + L
             * Always followed by exactly one byte : H H H H H H H H
             *   distance = (H << 3) + D + 1
             *
             * 0 1 L D D D S S  (64..127)
             *   Copy 3-4 bytes from block within 2kB distance
             *   state = S (copy S literals after this block)
             *   length = 3 + L
             * Always followed by exactly one byte : H H H H H H H H
             *   distance = (H << 3) + D + 1
             */
            needs_in!(1);
            let dist = (usize::from(src[inp]) << 3) + usize::from((inst >> 2) & 0x7) + 1;
            inp += 1;
            let Some(lb) = outp.checked_sub(dist) else {
                *dst_size = outp;
                return EResult::LookbehindOverrun;
            };
            lbcur = lb;
            lblen = usize::from(inst >> 5) + 1;
            nstate = usize::from(inst & 0x3);
        } else if u32::from(inst) & M3_MARKER != 0 {
            /* [M3]
             * 0 0 1 L L L L L  (32..63)
             *   Copy of small block within 16kB distance (preferably less than 34B)
             *   length = 2 + (L ?: 31 + (zero_bytes * 255) + non_zero_byte)
             * Always followed by exactly one LE16 :  D D D D D D D D : D D D D D D S S
             *   distance = D + 1
             *   state = S (copy S literals after this block)
             */
            lblen = usize::from(inst & 0x1f) + 2;
            if lblen == 2 {
                let offset = match consume_zero_byte_length(src, &mut inp) {
                    Ok(off) => off,
                    Err(err) => {
                        *dst_size = outp;
                        return err;
                    }
                };
                needs_in!(1);
                lblen += offset * 255 + 31 + usize::from(src[inp]);
                inp += 1;
            }
            needs_in!(2);
            let raw = usize::from(get_le16(&src[inp..inp + 2]));
            inp += 2;
            let dist = (raw >> 2) + 1;
            let Some(lb) = outp.checked_sub(dist) else {
                *dst_size = outp;
                return EResult::LookbehindOverrun;
            };
            lbcur = lb;
            nstate = raw & 0x3;
        } else if u32::from(inst) & M4_MARKER != 0 {
            /* [M4]
             * 0 0 0 1 H L L L  (16..31)
             *   Copy of a block within 16..48kB distance (preferably less than 10B)
             *   length = 2 + (L ?: 7 + (zero_bytes * 255) + non_zero_byte)
             * Always followed by exactly one LE16 :  D D D D D D D D : D D D D D D S S
             *   distance = 16384 + (H << 14) + D
             *   state = S (copy S literals after this block)
             *   End of stream is reached if distance == 16384
             */
            lblen = usize::from(inst & 0x7) + 2;
            if lblen == 2 {
                let offset = match consume_zero_byte_length(src, &mut inp) {
                    Ok(off) => off,
                    Err(err) => {
                        *dst_size = outp;
                        return err;
                    }
                };
                needs_in!(1);
                lblen += offset * 255 + 7 + usize::from(src[inp]);
                inp += 1;
            }
            needs_in!(2);
            let raw = usize::from(get_le16(&src[inp..inp + 2]));
            inp += 2;
            let dist_part = (usize::from(inst & 0x8) << 11) + (raw >> 2);
            nstate = raw & 0x3;
            let _ = nstate;
            if dist_part == 0 {
                /* Stream finished */
                break;
            }
            let dist = dist_part + 16384;
            let Some(lb) = outp.checked_sub(dist) else {
                *dst_size = outp;
                return EResult::LookbehindOverrun;
            };
            lbcur = lb;
        } else {
            /* [M1] Depends on the number of literals copied by the last instruction. */
            if state == 0 {
                /* If last instruction did not copy any literal (state == 0), this
                 * encoding will be a copy of 4 or more literal, and must be interpreted
                 * like this :
                 *
                 *    0 0 0 0 L L L L  (0..15)  : copy long literal string
                 *    length = 3 + (L ?: 15 + (zero_bytes * 255) + non_zero_byte)
                 *    state = 4  (no extra literals are copied)
                 */
                let mut len = usize::from(inst) + 3;
                if len == 3 {
                    let offset = match consume_zero_byte_length(src, &mut inp) {
                        Ok(off) => off,
                        Err(err) => {
                            *dst_size = outp;
                            return err;
                        }
                    };
                    needs_in!(1);
                    len += offset * 255 + 15 + usize::from(src[inp]);
                    inp += 1;
                }
                /* copy_literal_run */
                needs_in!(len);
                needs_out!(len);
                dst[outp..outp + len].copy_from_slice(&src[inp..inp + len]);
                outp += len;
                inp += len;
                state = 4;
                continue;
            } else if state != 4 {
                /* If last instruction used to copy between 1 to 3 literals (encoded in
                 * the instruction's opcode or distance), the instruction is a copy of a
                 * 2-byte block from the dictionary within a 1kB distance. It is worth
                 * noting that this instruction provides little savings since it uses 2
                 * bytes to encode a copy of 2 other bytes but it encodes the number of
                 * following literals for free. It must be interpreted like this :
                 *
                 *    0 0 0 0 D D S S  (0..15)  : copy 2 bytes from <= 1kB distance
                 *    length = 2
                 *    state = S (copy S literals after this block)
                 *  Always followed by exactly one byte : H H H H H H H H
                 *    distance = (H << 2) + D + 1
                 */
                needs_in!(1);
                nstate = usize::from(inst & 0x3);
                let dist = usize::from(inst >> 2) + (usize::from(src[inp]) << 2) + 1;
                inp += 1;
                let Some(lb) = outp.checked_sub(dist) else {
                    *dst_size = outp;
                    return EResult::LookbehindOverrun;
                };
                lbcur = lb;
                lblen = 2;
            } else {
                /* If last instruction used to copy 4 or more literals (as detected by
                 * state == 4), the instruction becomes a copy of a 3-byte block from the
                 * dictionary from a 2..3kB distance, and must be interpreted like this :
                 *
                 *    0 0 0 0 D D S S  (0..15)  : copy 3 bytes from 2..3 kB distance
                 *    length = 3
                 *    state = S (copy S literals after this block)
                 *  Always followed by exactly one byte : H H H H H H H H
                 *    distance = (H << 2) + D + 2049
                 */
                needs_in!(1);
                nstate = usize::from(inst & 0x3);
                let dist = usize::from(inst >> 2) + (usize::from(src[inp]) << 2) + 2049;
                inp += 1;
                let Some(lb) = outp.checked_sub(dist) else {
                    *dst_size = outp;
                    return EResult::LookbehindOverrun;
                };
                lbcur = lb;
                lblen = 3;
            }
        }

        needs_in!(nstate);
        needs_out!(lblen + nstate);

        /* Copy lookbehind byte-by-byte to preserve overlapping RLE-style copies. */
        for _ in 0..lblen {
            dst[outp] = dst[lbcur];
            outp += 1;
            lbcur += 1;
        }
        state = nstate;

        /* Copy trailing literals. */
        if nstate > 0 {
            dst[outp..outp + nstate].copy_from_slice(&src[inp..inp + nstate]);
            outp += nstate;
            inp += nstate;
        }
    }

    *dst_size = outp;
    if lblen != 3 {
        /* Ensure terminating M4 was encountered */
        return EResult::Error;
    }
    if inp == inp_end {
        EResult::Success
    } else if inp < inp_end {
        EResult::InputNotConsumed
    } else {
        EResult::InputOverrun
    }
}

/// Idiomatic safe wrapper around [`decompress`] returning `VlcResult<usize>`.
pub fn decompress_vlc(src: &[u8], dst: &mut [u8]) -> VlcResult<usize> {
    let mut out_size = 0;
    match decompress(src, dst, &mut out_size) {
        EResult::Success => Ok(out_size),
        err => Err(VlcError::from(err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_result_discriminants_match_upstream() {
        assert_eq!(M1_MARKER, 0x00);
        assert_eq!(M2_MARKER, 0x40);
        assert_eq!(M3_MARKER, 0x20);
        assert_eq!(M4_MARKER, 0x10);
        assert_eq!(MAX_255_COUNT, usize::MAX / 255 - 2);

        assert_eq!(EResult::LookbehindOverrun as i32, -4);
        assert_eq!(EResult::OutputOverrun as i32, -3);
        assert_eq!(EResult::InputOverrun as i32, -2);
        assert_eq!(EResult::Error as i32, -1);
        assert_eq!(EResult::Success as i32, 0);
        assert_eq!(EResult::InputNotConsumed as i32, 1);
        assert!(EResult::Success.is_success());
        assert!(!EResult::Error.is_success());
    }

    #[test]
    fn decompress_first_byte_literal_and_m4_eof() {
        // First byte 22 => len = 22 - 17 = 5 ("hello"), followed by M4 EOF (0x11, 0x00, 0x00).
        let src = [22, b'h', b'e', b'l', b'l', b'o', 0x11, 0x00, 0x00];
        let mut dst = [0u8; 16];
        let mut out_size = 0;

        let res = decompress(&src, &mut dst, &mut out_size);
        assert_eq!(res, EResult::Success);
        assert_eq!(out_size, 5);
        assert_eq!(&dst[..out_size], b"hello");
    }

    #[test]
    fn decompress_m2_overlapping_lookbehind_and_trailing_literal() {
        // First byte 19 => copy 2 literals ("ab"), state = 2.
        // M2 0x65 (01_1_001_01), H=0x00 => lblen = 4, dist = 2, nstate = 1 ("!").
        // M4 EOF (0x11, 0x00, 0x00).
        let src = [19, b'a', b'b', 0x65, 0x00, b'!', 0x11, 0x00, 0x00];
        let mut dst = [0u8; 16];
        let written = decompress_vlc(&src, &mut dst).expect("valid LZO stream");

        assert_eq!(written, 7);
        assert_eq!(&dst[..written], b"ababab!");
    }

    #[test]
    fn decompress_m3_and_m1_long_literal_run() {
        // First byte 22 => copy 5 literals ("hello"), state = 4.
        // M3 0x21 (L=1 => lblen=3), LE16 [0x10, 0x00] (raw=16 => dist=5, nstate=0) => "hel", state=0.
        // M1 (state=0) inst=1 (len=4) => copy "test", state=4.
        // M4 EOF (0x11, 0x00, 0x00).
        let src = [
            22, b'h', b'e', b'l', b'l', b'o', // literal
            0x21, 0x10, 0x00, // M3
            0x01, b't', b'e', b's', b't', // M1 literal run
            0x11, 0x00, 0x00, // M4 EOF
        ];
        let mut dst = [0u8; 32];
        let mut out_size = 0;

        let res = decompress(&src, &mut dst, &mut out_size);
        assert_eq!(res, EResult::Success);
        assert_eq!(out_size, 12);
        assert_eq!(&dst[..out_size], b"helloheltest");
    }

    #[test]
    fn decompress_detects_overruns_and_invalid_eof() {
        let mut dst = [0u8; 8];
        let mut out_size = 99;

        // Input shorter than 3 bytes.
        assert_eq!(decompress(&[22, b'a'], &mut dst, &mut out_size), EResult::InputOverrun);
        assert_eq!(out_size, 0);

        // Output buffer too small.
        let src = [22, b'h', b'e', b'l', b'l', b'o', 0x11, 0x00, 0x00];
        let mut small_dst = [0u8; 4];
        assert_eq!(decompress(&src, &mut small_dst, &mut out_size), EResult::OutputOverrun);
        assert_eq!(out_size, 0);

        // Lookbehind overrun (M2 referencing distance 2 when only 1 byte written).
        let bad_lb = [18, b'a', 0x65, 0x00, b'!', 0x11, 0x00, 0x00];
        assert_eq!(decompress(&bad_lb, &mut dst, &mut out_size), EResult::LookbehindOverrun);
        assert_eq!(out_size, 1);

        // Trailing unconsumed input after M4 EOF.
        let trailing = [22, b'h', b'e', b'l', b'l', b'o', 0x11, 0x00, 0x00, 0xAA];
        assert_eq!(decompress(&trailing, &mut dst, &mut out_size), EResult::InputNotConsumed);
        assert_eq!(out_size, 5);

        // Invalid terminating M4 length (0x12 => lblen = 4 != 3).
        let bad_eof = [22, b'h', b'e', b'l', b'l', b'o', 0x12, 0x00, 0x00];
        assert_eq!(decompress(&bad_eof, &mut dst, &mut out_size), EResult::Error);
        assert_eq!(out_size, 5);
    }
}
