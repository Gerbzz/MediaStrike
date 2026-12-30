//! Pure-Rust port of `videolan/vlc` `modules/mux/av1_pack.h` (AV1 sample packer).
//!
//! Upstream provenance:
//! - File: `modules/mux/av1_pack.h` (with OBU header/iterator primitives from `modules/packetizer/av1_obu.h`)
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Strips unwanted AV1 OBUs (`TEMPORAL_DELIMITER`, `PADDING`,
//! `REDUNDANT_FRAME_HEADER`, `TILE_LIST`) and strips the `obu_size` field from
//! the last remaining OBU per:
//! - AV1 ISOBMFF Mapping 2.4 (<https://aomediacodec.github.io/av1-isobmff/#sampleformat>)
//! - Matroska/WebM AV1 specification (<https://github.com/Matroska-Org/matroska-specification/blob/master/codec/av1.md>)

use crate::prelude::*;

/// Bit mask in the first OBU header byte for `obu_forbidden_bit` (0x80) and `obu_reserved_1bit` (0x01).
const AV1_OBU_HEADER_FORBIDDEN_OR_RESERVED_MASK: u8 = 0x81;
/// Bit mask in the first OBU header byte for `obu_extension_flag`.
const AV1_OBU_EXTENSION_FLAG_MASK: u8 = 0x04;
/// Bit mask in the first OBU header byte for `obu_has_size_field`.
const AV1_OBU_HAS_SIZE_FIELD_MASK: u8 = 0x02;

/// AV1 Open Bitstream Unit (OBU) types (`enum av1_obu_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Av1ObuType {
    Reserved0 = 0,
    SequenceHeader = 1,
    TemporalDelimiter = 2,
    FrameHeader = 3,
    TileGroup = 4,
    Metadata = 5,
    Frame = 6,
    RedundantFrameHeader = 7,
    TileList = 8,
    Reserved9 = 9,
    Reserved10 = 10,
    Reserved11 = 11,
    Reserved12 = 12,
    Reserved13 = 13,
    Reserved14 = 14,
    Padding = 15,
}

impl Av1ObuType {
    /// Decodes a 4-bit OBU type value (`(obu_header_byte >> 3) & 0x0F`).
    pub const fn from_u8(val: u8) -> Self {
        match val & 0x0F {
            0 => Self::Reserved0,
            1 => Self::SequenceHeader,
            2 => Self::TemporalDelimiter,
            3 => Self::FrameHeader,
            4 => Self::TileGroup,
            5 => Self::Metadata,
            6 => Self::Frame,
            7 => Self::RedundantFrameHeader,
            8 => Self::TileList,
            9 => Self::Reserved9,
            10 => Self::Reserved10,
            11 => Self::Reserved11,
            12 => Self::Reserved12,
            13 => Self::Reserved13,
            14 => Self::Reserved14,
            _ => Self::Padding,
        }
    }

    /// Returns whether this OBU type must be stripped when packing AV1 samples
    /// for ISOBMFF / Matroska / WebM.
    pub const fn is_stripped_in_packed_sample(self) -> bool {
        matches!(
            self,
            Self::TemporalDelimiter
                | Self::Padding
                | Self::RedundantFrameHeader
                | Self::TileList
        )
    }
}

/// Decodes an AV1 LEB128 unsigned integer (up to 8 bytes).
///
/// Returns `(value, encoded_byte_len)`. If the buffer terminates before the
/// stop bit (`0x80 == 0`) or exceeds 8 bytes without terminating, returns `(0, 0)`.
pub fn av1_leb128(buf: &[u8]) -> (u64, u8) {
    let mut val: u64 = 0;
    let mut len: u8 = 0;
    for (i, &byte) in buf.iter().take(8).enumerate() {
        val |= ((byte & 0x7F) as u64) << (i * 7);
        if (byte & 0x80) == 0 {
            len = (i + 1) as u8;
            break;
        }
    }
    if len != 0 {
        (val, len)
    } else {
        (0, 0)
    }
}

/// Returns the OBU type from the first header byte (`AV1_OBUGetType`).
#[inline]
pub fn av1_obu_get_type(buf: &[u8]) -> Option<Av1ObuType> {
    buf.first().map(|&b| Av1ObuType::from_u8((b >> 3) & 0x0F))
}

/// Returns `true` if `obu_has_size_field` is set (`AV1_OBUHasSizeField`).
#[inline]
pub fn av1_obu_has_size_field(buf: &[u8]) -> bool {
    buf.first()
        .is_some_and(|&b| (b & AV1_OBU_HAS_SIZE_FIELD_MASK) != 0)
}

/// Returns `true` if `obu_extension_flag` is set (`AV1_OBUHasExtensionField`).
#[inline]
pub fn av1_obu_has_extension_field(buf: &[u8]) -> bool {
    buf.first()
        .is_some_and(|&b| (b & AV1_OBU_EXTENSION_FLAG_MASK) != 0)
}

/// Returns `true` if `buf` is non-empty and its forbidden/reserved header bits are zero (`AV1_OBUIsValid`).
#[inline]
pub fn av1_obu_is_valid(buf: &[u8]) -> bool {
    buf.first()
        .is_some_and(|&b| (b & AV1_OBU_HEADER_FORBIDDEN_OR_RESERVED_MASK) == 0)
}

/// Reads the OBU payload size and LEB128 size-field byte length (`AV1_OBUSize`).
///
/// When `obu_has_size_field` is unset, returns `(remaining_payload_len, 0)` (or
/// `(0, 0)` if an extension header is indicated without enough bytes).
/// When `obu_has_size_field` is set, returns `(obu_size, leb128_len)` on success
/// or `(0, 0)` on malformed/truncated input or overflow beyond `u32::MAX`.
pub fn av1_obu_size(buf: &[u8]) -> (u32, u8) {
    if buf.is_empty() {
        return (0, 0);
    }
    let ext_len = usize::from(av1_obu_has_extension_field(buf));
    if !av1_obu_has_size_field(buf) {
        if buf.len() < 1 + ext_len {
            return (0, 0);
        }
        let payload_len = buf.len() - 1 - ext_len;
        return (payload_len.min(u32::MAX as usize) as u32, 0);
    }

    if buf.len() <= 1 + ext_len {
        return (0, 0);
    }
    let (size, size_len) = av1_leb128(&buf[1 + ext_len..]);
    if size_len == 0 || size > u32::MAX as u64 {
        return (0, 0);
    }
    (size as u32, size_len)
}

/// Stateful cursor iterating OBUs in an AV1 bitstream slice (`AV1_OBU_iterator_ctx_t`).
#[derive(Debug, Clone)]
pub struct Av1ObuIterator<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> Av1ObuIterator<'a> {
    /// Creates a new OBU iterator positioned at the start of `data` (`AV1_OBU_iterator_init`).
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    /// Advances to the next valid OBU and returns `(start_offset, byte_len)` (`AV1_OBU_iterate_next`).
    pub fn next_range(&mut self) -> Option<(usize, usize)> {
        let remain = self.data.get(self.offset..)?;
        if !av1_obu_is_valid(remain) {
            return None;
        }
        if !av1_obu_has_size_field(remain) {
            let start = self.offset;
            let len = remain.len();
            self.offset = self.data.len();
            return Some((start, len));
        }

        let (obu_size, size_len) = av1_obu_size(remain);
        if size_len == 0 {
            return None;
        }
        let header_len = 1 + usize::from(av1_obu_has_extension_field(remain));
        let total_len = (obu_size as usize)
            .checked_add(size_len as usize)?
            .checked_add(header_len)?;
        if total_len > remain.len() {
            return None;
        }

        let start = self.offset;
        self.offset += total_len;
        Some((start, total_len))
    }

    /// Advances to the next valid OBU slice.
    pub fn next_obu(&mut self) -> Option<&'a [u8]> {
        let (start, len) = self.next_range()?;
        Some(&self.data[start..start + len])
    }
}

/// Strips unwanted OBUs and removes the trailing OBU's `obu_size` field in place.
///
/// Mirrors the in-place buffer transformation of `AV1_Pack_Sample` in `av1_pack.h`.
pub fn av1_pack_bytes(buf: &mut Vec<u8>) {
    let mut last_obu_offset: Option<usize> = None;
    let mut offset = 0usize;

    loop {
        let next = {
            let mut iter = Av1ObuIterator { data: buf, offset };
            iter.next_range().map(|(start, len)| (start, len, iter.offset))
        };
        let Some((obu_offset, obu_len, next_offset)) = next else {
            break;
        };

        if av1_obu_get_type(&buf[obu_offset..]).is_some_and(Av1ObuType::is_stripped_in_packed_sample)
        {
            buf.drain(obu_offset..obu_offset + obu_len);
            offset = 0;
            last_obu_offset = None;
        } else {
            last_obu_offset = Some(obu_offset);
            offset = next_offset;
        }
    }

    if let Some(obu_offset) = last_obu_offset {
        if av1_obu_has_size_field(&buf[obu_offset..]) {
            let header_len = if av1_obu_has_extension_field(&buf[obu_offset..]) {
                2
            } else {
                1
            };
            let (_, size_len) = av1_obu_size(&buf[obu_offset..]);
            if size_len != 0 {
                let size_start = obu_offset + header_len;
                let size_end = size_start + size_len as usize;
                buf.drain(size_start..size_end);
                buf[obu_offset] &= !AV1_OBU_HAS_SIZE_FIELD_MASK;
            }
        }
    }
}

/// Packs an AV1 sample frame (`AV1_Pack_Sample` from `modules/mux/av1_pack.h`).
///
/// Strips `TEMPORAL_DELIMITER`, `PADDING`, `REDUNDANT_FRAME_HEADER`, and
/// `TILE_LIST` OBUs, strips the `obu_size` field from the final remaining OBU,
/// and returns `None` if no bytes remain (equivalent to `block_Release` + `NULL`).
pub fn av1_pack_sample(mut frame: VlcFrame) -> Option<VlcFrame> {
    av1_pack_bytes(&mut frame.data);
    if frame.data.is_empty() {
        None
    } else {
        Some(frame)
    }
}

/// Upstream C symbol alias for [`av1_pack_sample`].
#[allow(non_snake_case)]
#[inline]
pub fn AV1_Pack_Sample(frame: VlcFrame) -> Option<VlcFrame> {
    av1_pack_sample(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_obu(obu_type: Av1ObuType, ext: Option<u8>, payload: &[u8], with_size: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut hdr = ((obu_type as u8) & 0x0F) << 3;
        if ext.is_some() {
            hdr |= AV1_OBU_EXTENSION_FLAG_MASK;
        }
        if with_size {
            hdr |= AV1_OBU_HAS_SIZE_FIELD_MASK;
        }
        out.push(hdr);
        if let Some(ext_byte) = ext {
            out.push(ext_byte);
        }
        if with_size {
            let mut rem = payload.len() as u64;
            loop {
                let mut byte = (rem & 0x7F) as u8;
                rem >>= 7;
                if rem != 0 {
                    byte |= 0x80;
                }
                out.push(byte);
                if rem == 0 {
                    break;
                }
            }
        }
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn strips_unwanted_obus_and_last_size_field() {
        let mut sample = Vec::new();
        sample.extend_from_slice(&make_obu(Av1ObuType::TemporalDelimiter, None, &[], true));
        sample.extend_from_slice(&make_obu(
            Av1ObuType::SequenceHeader,
            None,
            &[0xAA, 0xBB],
            true,
        ));
        sample.extend_from_slice(&make_obu(
            Av1ObuType::RedundantFrameHeader,
            None,
            &[0x11],
            true,
        ));
        sample.extend_from_slice(&make_obu(
            Av1ObuType::Frame,
            None,
            &[0xDE, 0xAD, 0xBE, 0xEF],
            true,
        ));
        sample.extend_from_slice(&make_obu(
            Av1ObuType::TileList,
            None,
            &[0x22, 0x33],
            true,
        ));
        sample.extend_from_slice(&make_obu(Av1ObuType::Padding, None, &[0x00, 0x00], true));

        let mut frame = VlcFrame::new(sample);
        frame.pts = vlc_tick_from_ms(42);
        let packed = av1_pack_sample(frame).expect("frame should remain non-empty");
        assert_eq!(packed.pts, vlc_tick_from_ms(42));

        let mut expected = Vec::new();
        // SequenceHeader keeps its size field because it is not the last OBU.
        expected.extend_from_slice(&make_obu(
            Av1ObuType::SequenceHeader,
            None,
            &[0xAA, 0xBB],
            true,
        ));
        // Frame becomes the last OBU and loses its size field.
        expected.extend_from_slice(&make_obu(
            Av1ObuType::Frame,
            None,
            &[0xDE, 0xAD, 0xBE, 0xEF],
            false,
        ));
        assert_eq!(packed.data, expected);
    }

    #[test]
    fn strips_last_size_field_with_extension_header_and_multibyte_leb128() {
        let payload = vec![0x5A; 200]; // requires 2-byte LEB128 size field (0xC8, 0x01)
        let mut sample = Vec::new();
        sample.extend_from_slice(&make_obu(
            Av1ObuType::Metadata,
            Some(0x28),
            &[0x01, 0x02],
            true,
        ));
        sample.extend_from_slice(&make_obu(
            Av1ObuType::TileGroup,
            Some(0x40),
            &payload,
            true,
        ));

        let packed = AV1_Pack_Sample(VlcFrame::new(sample)).expect("non-empty sample");

        let mut expected = Vec::new();
        expected.extend_from_slice(&make_obu(
            Av1ObuType::Metadata,
            Some(0x28),
            &[0x01, 0x02],
            true,
        ));
        expected.extend_from_slice(&make_obu(
            Av1ObuType::TileGroup,
            Some(0x40),
            &payload,
            false,
        ));
        assert_eq!(packed.data, expected);
    }

    #[test]
    fn returns_none_when_only_stripped_obus_present() {
        let mut sample = Vec::new();
        sample.extend_from_slice(&make_obu(Av1ObuType::TemporalDelimiter, None, &[], true));
        sample.extend_from_slice(&make_obu(Av1ObuType::Padding, None, &[0xFF; 4], true));
        assert!(av1_pack_sample(VlcFrame::new(sample)).is_none());
    }

    #[test]
    fn handles_empty_or_invalid_obu_gracefully() {
        assert!(av1_pack_sample(VlcFrame::new(Vec::new())).is_none());

        // Forbidden bit set (0x80) -> iterator stops immediately; bytes stay untouched.
        let invalid = vec![0x80, 0x01, 0x02];
        let packed = av1_pack_sample(VlcFrame::new(invalid.clone())).expect("untouched bytes");
        assert_eq!(packed.data, invalid);
    }
}
