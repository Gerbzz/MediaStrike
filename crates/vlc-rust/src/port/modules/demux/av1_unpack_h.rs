//! AV1 samples expander (`modules/demux/av1_unpack.h`).
//!
//! Ported from `videolan/vlc` (`modules/demux/av1_unpack.h` and inline OBU
//! helpers from `modules/packetizer/av1_obu.h`).
//!
//! Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Minimal AV1 Temporal Delimiter OBU with `obu_has_size_field = 1` and `obu_size = 0`.
pub const AV1_TEMPORAL_DELIMITER_OBU: [u8; 2] = [0x12, 0x00];

/// Mask for the OBU header `obu_forbidden_bit` (0x80) and `obu_reserved_1bit` (0x01).
const OBU_HEADER_RESERVED_MASK: u8 = 0x81;

/// Mask for `obu_has_extension_flag` in the first OBU header byte.
const OBU_HAS_EXTENSION_FLAG: u8 = 0x04;

/// Mask for `obu_has_size_field` in the first OBU header byte.
const OBU_HAS_SIZE_FIELD: u8 = 0x02;

/// Mask matching `(obu_type << 3) | obu_has_size_field` (ignoring forbidden, extension, reserved).
const OBU_TYPE_AND_SIZE_MASK: u8 = 0x7A;

/// Expected value under [`OBU_TYPE_AND_SIZE_MASK`] for a sized Temporal Delimiter OBU (`type = 2`).
const OBU_SIZED_TEMPORAL_DELIMITER: u8 = 0x12;

/// Returns the number of bytes required to encode `v` as unsigned LEB128 (1..=5).
#[inline]
pub const fn leb128_expected(v: u32) -> u8 {
    if v < (1 << 7) {
        1
    } else if v < (1 << 14) {
        2
    } else if v < (1 << 21) {
        3
    } else if v < (1 << 28) {
        4
    } else {
        5
    }
}

/// Encodes `v` as unsigned LEB128 into `dst`, returning the number of bytes written.
pub fn leb128_write(mut v: u32, dst: &mut [u8]) -> VlcResult<usize> {
    let needed = usize::from(leb128_expected(v));
    if dst.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "destination slice too small for LEB128: need {needed}, got {}",
            dst.len()
        )));
    }
    for byte in dst.iter_mut().take(needed) {
        let low = (v & 0x7F) as u8;
        v >>= 7;
        *byte = if v == 0 { low } else { low | 0x80 };
    }
    Ok(needed)
}

#[inline]
const fn obu_has_size_field(header_byte: u8) -> bool {
    (header_byte & OBU_HAS_SIZE_FIELD) != 0
}

#[inline]
const fn obu_has_extension_field(header_byte: u8) -> bool {
    (header_byte & OBU_HAS_EXTENSION_FLAG) != 0
}

#[inline]
const fn obu_is_valid(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & OBU_HEADER_RESERVED_MASK) == 0
}

fn leb128_read(buf: &[u8]) -> Option<(u64, usize)> {
    let mut val = 0u64;
    for (i, &b) in buf.iter().take(8).enumerate() {
        val |= u64::from(b & 0x7F) << (i * 7);
        if (b & 0x80) == 0 {
            return Some((val, i + 1));
        }
    }
    None
}

fn obu_size_field(buf: &[u8]) -> Option<(u32, usize)> {
    if buf.is_empty() {
        return None;
    }
    let ext = usize::from(obu_has_extension_field(buf[0]));
    let size_offset = 1 + ext;
    if buf.len() <= size_offset {
        return None;
    }
    let (size, len) = leb128_read(&buf[size_offset..])?;
    let size_u32 = u32::try_from(size).ok()?;
    Some((size_u32, len))
}

/// Iterator over AV1 OBUs in a sample buffer, yielding `(offset, len)` byte spans.
struct Av1ObuIterator<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Av1ObuIterator<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
}

impl Iterator for Av1ObuIterator<'_> {
    type Item = (usize, usize);

    fn next(&mut self) -> Option<Self::Item> {
        let remain = self.data.get(self.pos..)?;
        if !obu_is_valid(remain) {
            return None;
        }
        let start = self.pos;
        if !obu_has_size_field(remain[0]) {
            self.pos = self.data.len();
            return Some((start, remain.len()));
        }

        let (obu_size, obu_size_len) = obu_size_field(remain)?;
        let header_len = 1usize + usize::from(obu_has_extension_field(remain[0]));
        let total_len = usize::try_from(obu_size)
            .ok()?
            .checked_add(obu_size_len)?
            .checked_add(header_len)?;
        if total_len > remain.len() {
            return None;
        }
        self.pos += total_len;
        Some((start, total_len))
    }
}

/// Expands the first OBU in `buf` that lacks `obu_has_size_field` by inserting
/// its LEB128 payload size and setting the `obu_has_size_field` header bit.
pub fn av1_unpack_sample_expand_size_bytes(buf: &mut Vec<u8>) -> VlcResult<()> {
    let target = {
        let mut iter = Av1ObuIterator::new(buf.as_slice());
        iter.find_map(|(offset, obu_len)| {
            let header = buf[offset];
            if obu_has_size_field(header) {
                return None;
            }
            let header_len = 1 + usize::from(obu_has_extension_field(header));
            if header_len > obu_len {
                // Stop scanning on truncated header, matching upstream `break`.
                return Some(None);
            }
            let payload_len = obu_len - header_len;
            Some(Some((offset, header_len, payload_len)))
        })
    };

    if let Some(Some((obu_offset, header_len, payload_len))) = target {
        let payload_u32 = u32::try_from(payload_len).map_err(|_| {
            VlcError::InvalidArg(format!("AV1 OBU payload exceeds u32::MAX: {payload_len}"))
        })?;
        let size_len = usize::from(leb128_expected(payload_u32));
        let insert_at = obu_offset + header_len;
        let old_len = buf.len();
        buf.resize(old_len + size_len, 0);
        buf.copy_within(insert_at..old_len, insert_at + size_len);
        leb128_write(payload_u32, &mut buf[insert_at..insert_at + size_len])?;
        buf[obu_offset] |= OBU_HAS_SIZE_FIELD;
    }

    Ok(())
}

/// Expands the missing last OBU size field on a [`VlcFrame`] in place.
pub fn av1_unpack_sample_expand_size(frame: &mut VlcFrame) -> VlcResult<()> {
    av1_unpack_sample_expand_size_bytes(&mut frame.data)
}

/// Restores the Temporal Delimiter OBU and missing OBU size field from MP4/MKV
/// sample format to full AV1 low-overhead bitstream format (AV1 ISOBMFF 2.4).
pub fn av1_unpack_sample_bytes(buf: &mut Vec<u8>) -> VlcResult<()> {
    av1_unpack_sample_expand_size_bytes(buf)?;
    if let Some(&first) = buf.first()
        && (first & OBU_HEADER_RESERVED_MASK) == 0
        && (first & OBU_TYPE_AND_SIZE_MASK) != OBU_SIZED_TEMPORAL_DELIMITER
    {
        let old_len = buf.len();
        buf.resize(old_len + AV1_TEMPORAL_DELIMITER_OBU.len(), 0);
        buf.copy_within(0..old_len, AV1_TEMPORAL_DELIMITER_OBU.len());
        buf[..AV1_TEMPORAL_DELIMITER_OBU.len()].copy_from_slice(&AV1_TEMPORAL_DELIMITER_OBU);
    }
    Ok(())
}

/// Restores the Temporal Delimiter OBU and missing OBU size field on a [`VlcFrame`].
pub fn av1_unpack_sample(frame: &mut VlcFrame) -> VlcResult<()> {
    av1_unpack_sample_bytes(&mut frame.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leb128_expected_and_write_boundaries() {
        assert_eq!(leb128_expected(0), 1);
        assert_eq!(leb128_expected(127), 1);
        assert_eq!(leb128_expected(128), 2);
        assert_eq!(leb128_expected((1 << 14) - 1), 2);
        assert_eq!(leb128_expected(1 << 14), 3);
        assert_eq!(leb128_expected((1 << 21) - 1), 3);
        assert_eq!(leb128_expected(1 << 21), 4);
        assert_eq!(leb128_expected((1 << 28) - 1), 4);
        assert_eq!(leb128_expected(1 << 28), 5);
        assert_eq!(leb128_expected(u32::MAX), 5);

        let mut buf = [0u8; 5];
        assert_eq!(leb128_write(0, &mut buf[..1]).unwrap(), 1);
        assert_eq!(buf[0], 0x00);

        assert_eq!(leb128_write(300, &mut buf[..2]).unwrap(), 2);
        assert_eq!(&buf[..2], &[0xAC, 0x02]);

        assert!(leb128_write(128, &mut buf[..1]).is_err());
    }

    #[test]
    fn unpack_sample_expands_last_obu_and_prepends_td() {
        // OBU 1: SEQUENCE_HEADER (type=1 -> 0x08 | size=0x02 = 0x0A), size=2, payload=[0xAA, 0xBB]
        // OBU 2: FRAME (type=6 -> 0x30, no size field), payload=[0x11, 0x22, 0x33]
        let mut frame = VlcFrame::new(vec![0x0A, 0x02, 0xAA, 0xBB, 0x30, 0x11, 0x22, 0x33]);
        av1_unpack_sample(&mut frame).unwrap();

        assert_eq!(
            frame.data,
            vec![
                0x12, 0x00, // Prepended Temporal Delimiter OBU
                0x0A, 0x02, 0xAA, 0xBB, // Original OBU 1
                0x32, 0x03, 0x11, 0x22, 0x33, // Expanded OBU 2 (has_size=1, size=3)
            ]
        );
    }

    #[test]
    fn unpack_sample_preserves_existing_td_and_handles_extension_header() {
        // Already starts with Temporal Delimiter [0x12, 0x00], followed by an OBU
        // with extension flag set (0x04) and no size field (type=6 -> 0x30 | 0x04 = 0x34),
        // extension byte 0x20, and 2-byte payload [0xDE, 0xAD].
        let mut frame = VlcFrame::new(vec![0x12, 0x00, 0x34, 0x20, 0xDE, 0xAD]);
        av1_unpack_sample(&mut frame).unwrap();

        assert_eq!(frame.data, vec![0x12, 0x00, 0x36, 0x20, 0x02, 0xDE, 0xAD]);
    }

    #[test]
    fn unpack_sample_handles_empty_and_truncated_gracefully() {
        let mut empty = VlcFrame::new(Vec::new());
        av1_unpack_sample(&mut empty).unwrap();
        assert!(empty.data.is_empty());

        // Truncated OBU with extension flag set and no extension byte (len=1 < header_len=2).
        // `expand_size` stops without modifying it, and `unpack` still prepends TD.
        let mut truncated = VlcFrame::new(vec![0x34]);
        av1_unpack_sample_expand_size(&mut truncated).unwrap();
        assert_eq!(truncated.data, vec![0x34]);
    }
}
