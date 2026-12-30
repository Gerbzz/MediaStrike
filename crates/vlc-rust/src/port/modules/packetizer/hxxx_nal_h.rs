//! Pure-Rust port of `videolan/vlc` `modules/packetizer/hxxx_nal.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/hxxx_nal.h` (with Annex B start-code lookup from
//!   `modules/packetizer/startcode_helper.h` and conversion from `modules/packetizer/hxxx_nal.c`)
//! - Copyright (C) 2014-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Common helpers for AVC (H.264) and HEVC (H.265) NAL units:
//! - Annex B 3-byte and 4-byte start code constants (`ANNEXB_STARTCODE4`, `ANNEXB_STARTCODE3`)
//! - Annex B start code stripping (`hxxx_strip_annexb_startcode`)
//! - Length-prefixed (xVC) and Annex B NAL unit iteration (`HxxxIteratorCtx`,
//!   `hxxx_iterator_init`, `hxxx_iterate_next`, `hxxx_annexb_iterate_next`)
//! - Annex B to length-prefixed xVC frame conversion (`hxxx_annexb_to_xvc`)

#![allow(unused_imports)]

use crate::prelude::*;

/// 4-byte Annex B start code (`annexb_startcode4`).
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// 3-byte Annex B start code (`annexb_startcode3`, equivalent to `&ANNEXB_STARTCODE4[1..]`).
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

/// Finds the byte offset of the first 3-byte Annex B start code (`0x00, 0x00, 0x01`)
/// in `data` (`startcode_FindAnnexB`).
#[inline]
pub fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == ANNEXB_STARTCODE3)
}

/// Strips a leading Annex B start code (`[0...] 0x00 0x00 0x01`) from `data`
/// (`hxxx_strip_AnnexB_startcode`).
///
/// If `data` begins with at least two `0x00` bytes followed immediately by `0x01`,
/// `*data` is advanced past the start code and `true` is returned. Otherwise
/// `*data` is left unchanged and `false` is returned.
#[inline]
pub fn hxxx_strip_annexb_startcode(data: &mut &[u8]) -> bool {
    let mut bitflow: u32 = 0;
    let mut slice = *data;

    while let Some((&byte, rest)) = slice.split_first() {
        if byte > 1 {
            break;
        }
        bitflow = (bitflow << 1) | u32::from(byte == 0);
        slice = rest;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                *data = slice;
                return true;
            }
            return false;
        }
    }

    false
}

/// Iterator context over length-prefixed (xVC) or Annex B NAL units (`hxxx_iterator_ctx_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HxxxIteratorCtx<'a> {
    /// Unconsumed slice of the packet buffer (`p_head..p_tail`).
    pub remaining: &'a [u8],
    /// NAL length prefix size in bytes (`1`, `2`, or `4`), or `0` if invalid/unused.
    pub nal_length_size: u8,
}

impl<'a> HxxxIteratorCtx<'a> {
    /// Initializes an iterator context (`hxxx_iterator_init`).
    ///
    /// `nal_length_size` is accepted when it is a power of two `<= 4` (`1`, `2`, or `4`);
    /// any other value sets `nal_length_size` to `0` (disabling length-prefixed iteration,
    /// while still permitting Annex B iteration).
    #[inline]
    pub const fn new(data: &'a [u8], nal_length_size: u8) -> Self {
        let valid_len = nal_length_size.is_power_of_two() && nal_length_size <= 4;
        Self {
            remaining: data,
            nal_length_size: if valid_len { nal_length_size } else { 0 },
        }
    }

    /// Advances to the next length-prefixed NAL unit (`hxxx_iterate_next`).
    #[inline]
    pub fn next_nal(&mut self) -> Option<&'a [u8]> {
        hxxx_iterate_next(self)
    }

    /// Advances to the next Annex B NAL unit, stripping its start code and trailing
    /// zero padding (`hxxx_annexb_iterate_next`).
    #[inline]
    pub fn next_annexb_nal(&mut self) -> Option<&'a [u8]> {
        hxxx_annexb_iterate_next(self)
    }
}

/// Initializes a NAL iterator context (`hxxx_iterator_init`).
#[inline]
pub const fn hxxx_iterator_init<'a>(data: &'a [u8], nal_length_size: u8) -> HxxxIteratorCtx<'a> {
    HxxxIteratorCtx::new(data, nal_length_size)
}

/// Reads the next length-prefixed NAL unit from `ctx` (`hxxx_iterate_next`).
///
/// Returns `None` if `nal_length_size` is `0`, fewer than `nal_length_size` bytes
/// remain, or the encoded NAL length exceeds the remaining buffer.
#[inline]
pub fn hxxx_iterate_next<'a>(ctx: &mut HxxxIteratorCtx<'a>) -> Option<&'a [u8]> {
    let len_size = usize::from(ctx.nal_length_size);
    if len_size == 0 || ctx.remaining.len() < len_size {
        return None;
    }

    let (len_bytes, rest) = ctx.remaining.split_at(len_size);
    ctx.remaining = rest;

    let mut nal_size: usize = 0;
    for &b in len_bytes {
        nal_size = (nal_size << 8) | usize::from(b);
    }

    if nal_size > ctx.remaining.len() {
        return None;
    }

    let (nal, tail) = ctx.remaining.split_at(nal_size);
    ctx.remaining = tail;
    Some(nal)
}

/// Reads the next Annex B NAL unit from `ctx` (`hxxx_annexb_iterate_next`).
///
/// Locates the next `0x00 0x00 0x01` start code, spans up to the following start code
/// (or end of buffer), strips trailing `0x00` bytes (handling 4-byte start code boundaries),
/// and strips the leading Annex B start code.
#[inline]
pub fn hxxx_annexb_iterate_next<'a>(ctx: &mut HxxxIteratorCtx<'a>) -> Option<&'a [u8]> {
    if ctx.remaining.is_empty() {
        return None;
    }

    let start = startcode_find_annexb(ctx.remaining)?;
    let head = &ctx.remaining[start..];

    let mut end = match startcode_find_annexb(&head[3..]) {
        Some(rel_end) => 3 + rel_end,
        None => head.len(),
    };

    // Fix 3-byte to 4-byte startcode offset and strip any trailing zeros.
    while end > 0 && head[end - 1] == 0 {
        end -= 1;
    }

    let mut nal = &head[..end];
    ctx.remaining = &head[end..];

    if hxxx_strip_annexb_startcode(&mut nal) {
        Some(nal)
    } else {
        None
    }
}

/// Converts an Annex B NAL buffer into a length-prefixed (xVC) frame (`hxxx_AnnexB_to_xVC`).
///
/// `nal_length_size` must be `1`, `2`, or `4`. Returns `None` if `frame.data` is empty,
/// does not begin with `0x00`, contains no Annex B start codes, has an invalid
/// `nal_length_size`, or contains a NAL unit whose payload exceeds the maximum
/// value representable by `nal_length_size` bytes.
pub fn hxxx_annexb_to_xvc(frame: VlcFrame, nal_length_size: u8) -> Option<VlcFrame> {
    if !nal_length_size.is_power_of_two() || nal_length_size > 4 {
        return None;
    }
    if frame.data.is_empty() || frame.data[0] != 0 {
        return None;
    }

    struct NalSpan {
        start: usize,
        prefix: usize,
    }

    let mut nals: Vec<NalSpan> = Vec::with_capacity(16);
    let mut bitflow: u32 = 0;

    for (pos, &byte) in frame.data.iter().enumerate() {
        bitflow <<= 1;
        if byte == 0 {
            bitflow |= 1;
        } else if byte == 0x01 && (bitflow & 0x06) == 0x06 {
            let prefix = if (bitflow & 0x08) != 0 { 4 } else { 3 };
            let start = pos + 1 - prefix;
            nals.push(NalSpan { start, prefix });
        }
    }

    if nals.is_empty() {
        return None;
    }

    let prefix_len = usize::from(nal_length_size);
    let total_payload: usize = nals
        .iter()
        .enumerate()
        .map(|(idx, span)| {
            let payload_start = span.start + span.prefix;
            let payload_end = if idx + 1 < nals.len() {
                nals[idx + 1].start
            } else {
                frame.data.len()
            };
            payload_end - payload_start
        })
        .sum();

    let mut out = Vec::with_capacity(nals.len() * prefix_len + total_payload);
    for (idx, span) in nals.iter().enumerate() {
        let payload_start = span.start + span.prefix;
        let payload_end = if idx + 1 < nals.len() {
            nals[idx + 1].start
        } else {
            frame.data.len()
        };
        let payload = &frame.data[payload_start..payload_end];

        match nal_length_size {
            1 => {
                let len = u8::try_from(payload.len()).ok()?;
                out.push(len);
            }
            2 => {
                let len = u16::try_from(payload.len()).ok()?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            4 => {
                let len = u32::try_from(payload.len()).ok()?;
                out.extend_from_slice(&len.to_be_bytes());
            }
            _ => return None,
        }
        out.extend_from_slice(payload);
    }

    Some(VlcFrame {
        data: out,
        pts: frame.pts,
        dts: frame.dts,
        length: frame.length,
        flags: frame.flags,
        nb_samples: frame.nb_samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_startcode_constants_and_strip() {
        assert_eq!(ANNEXB_STARTCODE4, [0x00, 0x00, 0x00, 0x01]);
        assert_eq!(ANNEXB_STARTCODE3, &ANNEXB_STARTCODE4[1..]);

        let buf3 = [0x00, 0x00, 0x01, 0x67, 0x42];
        let mut slice = &buf3[..];
        assert!(hxxx_strip_annexb_startcode(&mut slice));
        assert_eq!(slice, &[0x67, 0x42]);

        let buf4 = [0x00, 0x00, 0x00, 0x01, 0x68, 0xce];
        let mut slice4 = &buf4[..];
        assert!(hxxx_strip_annexb_startcode(&mut slice4));
        assert_eq!(slice4, &[0x68, 0xce]);

        // Insufficient leading zeros or non-startcode leaves slice unchanged.
        let bad = [0x00, 0x01, 0x65];
        let mut bad_slice = &bad[..];
        assert!(!hxxx_strip_annexb_startcode(&mut bad_slice));
        assert_eq!(bad_slice, &bad[..]);

        let only_zeros = [0x00, 0x00, 0x00];
        let mut zero_slice = &only_zeros[..];
        assert!(!hxxx_strip_annexb_startcode(&mut zero_slice));
        assert_eq!(zero_slice, &only_zeros[..]);
    }

    #[test]
    fn test_xvc_iterator_valid_and_invalid_sizes() {
        // Invalid length sizes (0, 3, 5) yield nal_length_size == 0 and stop immediately.
        for bad_size in [0u8, 3, 5, 8] {
            let mut ctx = hxxx_iterator_init(&[0x00, 0x01, 0x65], bad_size);
            assert_eq!(ctx.nal_length_size, 0);
            assert_eq!(hxxx_iterate_next(&mut ctx), None);
        }

        // 2-byte big-endian length prefixes: [len=2: 0x67, 0x42], [len=3: 0x68, 0xce, 0x3c]
        let xvc2 = [0x00, 0x02, 0x67, 0x42, 0x00, 0x03, 0x68, 0xce, 0x3c];
        let mut ctx2 = hxxx_iterator_init(&xvc2, 2);
        assert_eq!(ctx2.nal_length_size, 2);
        assert_eq!(hxxx_iterate_next(&mut ctx2), Some(&[0x67, 0x42][..]));
        assert_eq!(hxxx_iterate_next(&mut ctx2), Some(&[0x68, 0xce, 0x3c][..]));
        assert_eq!(hxxx_iterate_next(&mut ctx2), None);

        // Truncated NAL length returns None.
        let truncated = [0x00, 0x00, 0x00, 0x05, 0x65, 0x88];
        let mut ctx4 = hxxx_iterator_init(&truncated, 4);
        assert_eq!(hxxx_iterate_next(&mut ctx4), None);
    }

    #[test]
    fn test_annexb_iterator_mixed_startcodes_and_trailing_zeros() {
        let annexb = [
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, // 4-byte startcode + trailing zero
            0x00, 0x00, 0x00, 0x01, 0x68, 0xce, // 4-byte startcode
            0x00, 0x00, 0x01, 0x65, 0x88, 0x00, 0x00, // 3-byte startcode + trailing zeros
        ];
        let mut ctx = hxxx_iterator_init(&annexb, 0);
        assert_eq!(hxxx_annexb_iterate_next(&mut ctx), Some(&[0x67, 0x42][..]));
        assert_eq!(hxxx_annexb_iterate_next(&mut ctx), Some(&[0x68, 0xce][..]));
        assert_eq!(hxxx_annexb_iterate_next(&mut ctx), Some(&[0x65, 0x88][..]));
        assert_eq!(hxxx_annexb_iterate_next(&mut ctx), None);
    }

    #[test]
    fn test_annexb_to_xvc_conversion_and_roundtrip() {
        let mut frame = VlcFrame::new(vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e, // NAL 1 (4-byte startcode)
            0x00, 0x00, 0x01, 0x68, 0xce, // NAL 2 (3-byte startcode)
        ]);
        frame.pts = 123_456;
        frame.dts = 120_000;
        frame.flags = 0x04;

        let xvc = hxxx_annexb_to_xvc(frame, 4).expect("valid Annex B to 4-byte xVC");
        assert_eq!(xvc.pts, 123_456);
        assert_eq!(xvc.dts, 120_000);
        assert_eq!(xvc.flags, 0x04);
        assert_eq!(
            xvc.data,
            vec![
                0x00, 0x00, 0x00, 0x04, 0x67, 0x42, 0x00, 0x1e, //
                0x00, 0x00, 0x00, 0x02, 0x68, 0xce, //
            ]
        );

        let mut iter = hxxx_iterator_init(&xvc.data, 4);
        assert_eq!(iter.next_nal(), Some(&[0x67, 0x42, 0x00, 0x1e][..]));
        assert_eq!(iter.next_nal(), Some(&[0x68, 0xce][..]));
        assert_eq!(iter.next_nal(), None);

        // Non-zero leading byte or empty input fails cleanly.
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![]), 4).is_none());
        assert!(hxxx_annexb_to_xvc(VlcFrame::new(vec![0x67, 0x42]), 4).is_none());
    }
}
