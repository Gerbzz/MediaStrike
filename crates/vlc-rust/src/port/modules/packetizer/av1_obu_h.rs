//! Pure-Rust port of `videolan/vlc` `modules/packetizer/av1_obu.h`.
//!
//! AV1 Open Bitstream Unit (OBU) header, LEB128, metadata type, and iterator
//! primitives, along with header-level sequence/frame/HDR metadata types.
//!
//! # Provenance
//! Ported from `videolan/vlc` (`modules/packetizer/av1_obu.h`),
//! Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN,
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Raw OBU type constants matching `enum av1_obu_type_e`.
pub const AV1_OBU_RESERVED_0: u8 = 0;
pub const AV1_OBU_SEQUENCE_HEADER: u8 = 1;
pub const AV1_OBU_TEMPORAL_DELIMITER: u8 = 2;
pub const AV1_OBU_FRAME_HEADER: u8 = 3;
pub const AV1_OBU_TILE_GROUP: u8 = 4;
pub const AV1_OBU_METADATA: u8 = 5;
pub const AV1_OBU_FRAME: u8 = 6;
pub const AV1_OBU_REDUNDANT_FRAME_HEADER: u8 = 7;
pub const AV1_OBU_TILE_LIST: u8 = 8;
pub const AV1_OBU_RESERVED_START_9: u8 = 9;
pub const AV1_OBU_RESERVED_END_14: u8 = 14;
pub const AV1_OBU_PADDING: u8 = 15;

/// Raw OBU metadata type constants matching `enum av1_obu_metadata_type_e`.
pub const AV1_METADATA_TYPE_RESERVED: u32 = 0;
pub const AV1_METADATA_TYPE_HDR_CLL: u32 = 1;
pub const AV1_METADATA_TYPE_HDR_MDCV: u32 = 2;
pub const AV1_METADATA_TYPE_SCALABILITY: u32 = 3;
pub const AV1_METADATA_TYPE_ITUT_T35: u32 = 4;
pub const AV1_METADATA_TYPE_TIMECODE: u32 = 5;
pub const AV1_METADATA_TYPE_USER_PRIVATE_START_6: u32 = 6;
pub const AV1_METADATA_TYPE_USER_PRIVATE_END_31: u32 = 31;
pub const AV1_METADATA_TYPE_RESERVED_START_32: u32 = 32;

/// Decodes an AV1 LEB128 unsigned integer from `buf` (at most 8 bytes).
///
/// Mirrors `leb128()` in `modules/packetizer/av1_obu.h`.
/// Returns `Some((value, len))` if a terminating byte (MSB == 0) is found within
/// the first 8 bytes of `buf`, or `None` otherwise.
pub fn leb128(buf: &[u8]) -> Option<(u64, u8)> {
    let mut val: u64 = 0;
    for (i, &byte) in buf.iter().take(8).enumerate() {
        val |= u64::from(byte & 0x7F) << (i * 7);
        if (byte & 0x80) == 0 {
            return Some((val, (i + 1) as u8));
        }
    }
    None
}

/// AV1 OBU types (`enum av1_obu_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Av1ObuType {
    Reserved0,
    SequenceHeader,
    TemporalDelimiter,
    FrameHeader,
    TileGroup,
    Metadata,
    Frame,
    RedundantFrameHeader,
    TileList,
    Reserved(u8),
    Padding,
}

impl Av1ObuType {
    /// Converts a 4-bit OBU type code into `Av1ObuType`.
    pub const fn from_raw(raw: u8) -> Self {
        match raw & 0x0F {
            AV1_OBU_RESERVED_0 => Self::Reserved0,
            AV1_OBU_SEQUENCE_HEADER => Self::SequenceHeader,
            AV1_OBU_TEMPORAL_DELIMITER => Self::TemporalDelimiter,
            AV1_OBU_FRAME_HEADER => Self::FrameHeader,
            AV1_OBU_TILE_GROUP => Self::TileGroup,
            AV1_OBU_METADATA => Self::Metadata,
            AV1_OBU_FRAME => Self::Frame,
            AV1_OBU_REDUNDANT_FRAME_HEADER => Self::RedundantFrameHeader,
            AV1_OBU_TILE_LIST => Self::TileList,
            AV1_OBU_PADDING => Self::Padding,
            v => Self::Reserved(v),
        }
    }

    /// Returns the 4-bit raw OBU type value.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Reserved0 => AV1_OBU_RESERVED_0,
            Self::SequenceHeader => AV1_OBU_SEQUENCE_HEADER,
            Self::TemporalDelimiter => AV1_OBU_TEMPORAL_DELIMITER,
            Self::FrameHeader => AV1_OBU_FRAME_HEADER,
            Self::TileGroup => AV1_OBU_TILE_GROUP,
            Self::Metadata => AV1_OBU_METADATA,
            Self::Frame => AV1_OBU_FRAME,
            Self::RedundantFrameHeader => AV1_OBU_REDUNDANT_FRAME_HEADER,
            Self::TileList => AV1_OBU_TILE_LIST,
            Self::Reserved(v) => v & 0x0F,
            Self::Padding => AV1_OBU_PADDING,
        }
    }
}

/// Extracts the OBU type from the first header byte (`AV1_OBUGetType`).
pub fn av1_obu_get_type(buf: &[u8]) -> Option<Av1ObuType> {
    buf.first()
        .map(|&b| Av1ObuType::from_raw((b >> 3) & 0x0F))
}

/// Returns `true` if `obu_has_size_field` is set in the OBU header (`AV1_OBUHasSizeField`).
pub fn av1_obu_has_size_field(buf: &[u8]) -> bool {
    buf.first().is_some_and(|&b| (b & 0x02) != 0)
}

/// Returns `true` if `obu_extension_flag` is set in the OBU header (`AV1_OBUHasExtensionField`).
pub fn av1_obu_has_extension_field(buf: &[u8]) -> bool {
    buf.first().is_some_and(|&b| (b & 0x04) != 0)
}

/// Checks whether the OBU header has non-empty data and valid forbidden/reserved bits (`AV1_OBUIsValid`).
pub fn av1_obu_is_valid(buf: &[u8]) -> bool {
    buf.first().is_some_and(|&b| (b & 0x81) == 0)
}

/// Checks whether the OBU belongs to the base temporal and spatial layer (`AV1_OBUIsBaseLayer`).
pub fn av1_obu_is_base_layer(buf: &[u8]) -> bool {
    !av1_obu_has_extension_field(buf) || buf.len() < 2 || (buf[1] >> 3) == 0
}

/// Computes the OBU payload size and the byte length of its LEB128 size field (`AV1_OBUSize`).
///
/// When `obu_has_size_field` is clear, returns `Some((payload_size, 0))` if the buffer
/// contains the full header and fits in `u32`.
/// When `obu_has_size_field` is set, returns `Some((obu_size, leb128_len))`, or `None` if
/// the buffer is too short, the LEB128 encoding is invalid, or `obu_size > u32::MAX`.
pub fn av1_obu_size(buf: &[u8]) -> Option<(u32, u8)> {
    if buf.is_empty() {
        return None;
    }
    let has_ext = av1_obu_has_extension_field(buf);
    if !av1_obu_has_size_field(buf) {
        if has_ext && buf.len() < 2 {
            return None;
        }
        let header_len = 1 + usize::from(has_ext);
        let payload_len = buf.len() - header_len;
        let size = u32::try_from(payload_len).ok()?;
        return Some((size, 0));
    }

    let size_offset = 1 + usize::from(has_ext);
    if buf.len() <= size_offset {
        return None;
    }
    let (size, len) = leb128(&buf[size_offset..])?;
    if len == 0 || size > u64::from(u32::MAX) {
        return None;
    }
    Some((size as u32, len))
}

/// Skips the OBU header (base header, optional extension byte, optional LEB128 size field)
/// and returns the remaining payload slice (`AV1_OBUSkipHeader`).
pub fn av1_obu_skip_header(buf: &[u8]) -> Option<&[u8]> {
    if buf.is_empty() {
        return None;
    }
    let mut header_len = 1 + usize::from(av1_obu_has_extension_field(buf));
    if av1_obu_has_size_field(buf) {
        let (_, size_len) = av1_obu_size(buf)?;
        if size_len == 0 {
            return None;
        }
        header_len += usize::from(size_len);
    }
    if header_len > buf.len() {
        return None;
    }
    Some(&buf[header_len..])
}

/// Metadata OBU types (`enum av1_obu_metadata_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Av1ObuMetadataType {
    Reserved(u32),
    HdrCll,
    HdrMdcv,
    Scalability,
    ItutT35,
    Timecode,
    UserPrivate(u32),
}

impl Av1ObuMetadataType {
    /// Converts a decoded 32-bit metadata type value into `Av1ObuMetadataType`.
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            AV1_METADATA_TYPE_HDR_CLL => Self::HdrCll,
            AV1_METADATA_TYPE_HDR_MDCV => Self::HdrMdcv,
            AV1_METADATA_TYPE_SCALABILITY => Self::Scalability,
            AV1_METADATA_TYPE_ITUT_T35 => Self::ItutT35,
            AV1_METADATA_TYPE_TIMECODE => Self::Timecode,
            AV1_METADATA_TYPE_USER_PRIVATE_START_6..=AV1_METADATA_TYPE_USER_PRIVATE_END_31 => {
                Self::UserPrivate(raw)
            }
            other => Self::Reserved(other),
        }
    }

    /// Returns the raw 32-bit metadata type value.
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::HdrCll => AV1_METADATA_TYPE_HDR_CLL,
            Self::HdrMdcv => AV1_METADATA_TYPE_HDR_MDCV,
            Self::Scalability => AV1_METADATA_TYPE_SCALABILITY,
            Self::ItutT35 => AV1_METADATA_TYPE_ITUT_T35,
            Self::Timecode => AV1_METADATA_TYPE_TIMECODE,
            Self::UserPrivate(v) | Self::Reserved(v) => v,
        }
    }
}

/// Extracts the metadata type from an `AV1_OBU_METADATA` OBU (`AV1_OBUGetMetadataType`).
///
/// Returns `Av1ObuMetadataType::Reserved(0)` if the header cannot be skipped,
/// the payload is empty, or the LEB128 type exceeds `u32::MAX`.
pub fn av1_obu_get_metadata_type(buf: &[u8]) -> Av1ObuMetadataType {
    let Some(payload) = av1_obu_skip_header(buf) else {
        return Av1ObuMetadataType::Reserved(AV1_METADATA_TYPE_RESERVED);
    };
    if payload.is_empty() {
        return Av1ObuMetadataType::Reserved(AV1_METADATA_TYPE_RESERVED);
    }
    let Some((raw_type, len)) = leb128(payload) else {
        return Av1ObuMetadataType::Reserved(AV1_METADATA_TYPE_RESERVED);
    };
    if len == 0 || raw_type > u64::from(u32::MAX) {
        return Av1ObuMetadataType::Reserved(AV1_METADATA_TYPE_RESERVED);
    }
    Av1ObuMetadataType::from_raw(raw_type as u32)
}

/// Mastering display color volume fields from `av1_OBU_hdr_metadata_t::mastering`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1ObuHdrMastering {
    /// Display primaries in G, B, R / x, y order.
    pub primaries: [u16; 3 * 2],
    /// White point chromaticity coordinates (x, y).
    pub white_point: [u16; 2],
    /// Maximum display mastering luminance.
    pub max_luminance: u32,
    /// Minimum display mastering luminance.
    pub min_luminance: u32,
}

/// Content light level fields from `av1_OBU_hdr_metadata_t::lighting`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1ObuHdrLighting {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Typed HDR metadata payload replacing the C union in `av1_OBU_hdr_metadata_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Av1ObuHdrMetadataPayload {
    Mastering(Av1ObuHdrMastering),
    Lighting(Av1ObuHdrLighting),
}

/// Parsed AV1 HDR metadata (`av1_OBU_hdr_metadata_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Av1ObuHdrMetadata {
    pub metadata_type: Av1ObuMetadataType,
    pub payload: Av1ObuHdrMetadataPayload,
}

/// AV1 frame types (`enum av1_frame_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Av1FrameType {
    Key = 0,
    Inter = 1,
    IntraOnly = 2,
    Switch = 3,
}

impl Av1FrameType {
    /// Converts a 2-bit frame type value into `Av1FrameType`.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::Key),
            1 => Some(Self::Inter),
            2 => Some(Self::IntraOnly),
            3 => Some(Self::Switch),
            _ => None,
        }
    }
}

/// Colorimetry tuple corresponding to `AV1_get_colorimetry` output parameters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1Colorimetry {
    pub primaries: u32,
    pub transfer: u32,
    pub space: u32,
    pub range: u32,
}

/// Profile, level, and tier tuple corresponding to `AV1_get_profile_level` output parameters.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1ProfileLevel {
    pub profile: i32,
    pub level: i32,
    pub tier: i32,
}

/// Contract for parsed AV1 sequence headers (`av1_OBU_sequence_header_t`).
pub trait Av1SequenceHeader {
    fn max_dimensions(&self) -> (u32, u32);
    fn profile_level(&self) -> Av1ProfileLevel;
    fn colorimetry(&self) -> Option<Av1Colorimetry>;
    fn frame_rate(&self) -> Option<VlcRational>;
    fn has_super_res(&self) -> bool;
    fn chroma(&self) -> VlcFourcc;
    fn header_eq(&self, other: &Self) -> bool;
}

/// Contract for parsed AV1 frame headers (`av1_OBU_frame_header_t`).
pub trait Av1FrameHeader {
    fn frame_type(&self) -> Av1FrameType;
    fn is_visible(&self) -> bool;
}

/// Zero-copy iterator over OBUs in an AV1 bitstream (`AV1_OBU_iterator_ctx_t`).
#[derive(Debug, Clone)]
pub struct Av1ObuIterator<'a> {
    remaining: &'a [u8],
}

impl<'a> Av1ObuIterator<'a> {
    /// Initializes an OBU iterator over `data` (`AV1_OBU_iterator_init`).
    pub fn new(data: &'a [u8]) -> Self {
        Self { remaining: data }
    }

    /// Returns the unconsumed tail of the bitstream.
    pub fn remaining(&self) -> &'a [u8] {
        self.remaining
    }

    /// Advances to the next valid OBU and returns its complete slice (`AV1_OBU_iterate_next`).
    ///
    /// If the current OBU lacks `obu_has_size_field`, the entire remaining buffer
    /// is returned as the final OBU. Returns `None` on empty, invalid, or truncated OBUs.
    pub fn next_obu(&mut self) -> Option<&'a [u8]> {
        if !av1_obu_is_valid(self.remaining) {
            return None;
        }
        if !av1_obu_has_size_field(self.remaining) {
            let obu = self.remaining;
            self.remaining = &[];
            return Some(obu);
        }

        let (obu_size, obu_size_len) = av1_obu_size(self.remaining)?;
        if obu_size_len == 0 {
            return None;
        }
        let header_len =
            1 + usize::from(av1_obu_has_extension_field(self.remaining)) + usize::from(obu_size_len);
        let total_len = usize::try_from(obu_size).ok()?.checked_add(header_len)?;
        if total_len > self.remaining.len() {
            return None;
        }

        let (obu, rest) = self.remaining.split_at(total_len);
        self.remaining = rest;
        Some(obu)
    }
}

impl<'a> Iterator for Av1ObuIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        self.next_obu()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_leb128_decoding() {
        assert_eq!(leb128(&[]), None);
        assert_eq!(leb128(&[0x00]), Some((0, 1)));
        assert_eq!(leb128(&[0x7F]), Some((127, 1)));
        assert_eq!(leb128(&[0x85, 0x01]), Some((133, 2)));
        assert_eq!(leb128(&[0x80, 0x80]), None);
        assert_eq!(leb128(&[0x80; 8]), None);
        assert_eq!(
            leb128(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01]),
            Some((1_u64 << 49, 8))
        );
    }

    #[test]
    fn test_obu_header_flags_and_type() {
        // Sequence header (type 1), size field set: (1 << 3) | 0x02 = 0x0A
        let seq = [0x0A, 0x01, 0xFF];
        assert!(av1_obu_is_valid(&seq));
        assert_eq!(av1_obu_get_type(&seq), Some(Av1ObuType::SequenceHeader));
        assert!(av1_obu_has_size_field(&seq));
        assert!(!av1_obu_has_extension_field(&seq));
        assert!(av1_obu_is_base_layer(&seq));

        // Forbidden bit or trailing reserved bit makes OBU invalid
        assert!(!av1_obu_is_valid(&[]));
        assert!(!av1_obu_is_valid(&[0x8A]));
        assert!(!av1_obu_is_valid(&[0x0B]));

        // Extension header layer check
        assert!(av1_obu_is_base_layer(&[0x0E, 0x07]));
        assert!(!av1_obu_is_base_layer(&[0x0E, 0x08]));
        assert!(!av1_obu_is_base_layer(&[0x0E, 0x20]));
        assert!(av1_obu_is_base_layer(&[0x0E]));
    }

    #[test]
    fn test_obu_size_and_skip_header() {
        // Unsized OBU without extension
        let unsized_obu = [0x08, 0x11, 0x22, 0x33];
        assert_eq!(av1_obu_size(&unsized_obu), Some((3, 0)));
        assert_eq!(av1_obu_skip_header(&unsized_obu), Some(&[0x11, 0x22, 0x33][..]));

        // Unsized OBU with extension, truncated to 1 byte
        assert_eq!(av1_obu_size(&[0x0C]), None);
        assert_eq!(av1_obu_skip_header(&[0x0C]), None);

        // Sized OBU with extension and 2-byte LEB128
        let sized_ext = [0x0E, 0x00, 0x82, 0x01, 0xAB];
        assert_eq!(av1_obu_size(&sized_ext), Some((130, 2)));
        assert_eq!(av1_obu_skip_header(&sized_ext), Some(&[0xAB][..]));

        // Size exceeding u32::MAX must fail
        let overflow = [0x0A, 0x80, 0x80, 0x80, 0x80, 0x10];
        assert_eq!(av1_obu_size(&overflow), None);
        assert_eq!(av1_obu_skip_header(&overflow), None);
    }

    #[test]
    fn test_metadata_type_extraction() {
        // Metadata OBU (type 5 = 0x28), size field set (0x2A), size=1, type=HDR_CLL (1)
        let hdr_cll = [0x2A, 0x01, 0x01];
        assert_eq!(av1_obu_get_metadata_type(&hdr_cll), Av1ObuMetadataType::HdrCll);

        // User private metadata type (10)
        let user_priv = [0x2A, 0x01, 10];
        assert_eq!(
            av1_obu_get_metadata_type(&user_priv),
            Av1ObuMetadataType::UserPrivate(10)
        );

        // Reserved metadata type (>= 32)
        let reserved = [0x2A, 0x01, 40];
        assert_eq!(
            av1_obu_get_metadata_type(&reserved),
            Av1ObuMetadataType::Reserved(40)
        );

        // Empty payload defaults to Reserved(0)
        assert_eq!(
            av1_obu_get_metadata_type(&[0x2A, 0x00]),
            Av1ObuMetadataType::Reserved(0)
        );
    }

    #[test]
    fn test_obu_iterator() {
        // Temporal delimiter (type 2, sized, size 0) + Sequence header (type 1, sized, size 2)
        let stream = [0x12, 0x00, 0x0A, 0x02, 0xAA, 0xBB];
        let mut iter = Av1ObuIterator::new(&stream);
        assert_eq!(iter.next(), Some(&[0x12, 0x00][..]));
        assert_eq!(iter.next(), Some(&[0x0A, 0x02, 0xAA, 0xBB][..]));
        assert_eq!(iter.next(), None);
        assert!(iter.remaining().is_empty());

        // Unsized final OBU consumes the rest of the buffer
        let unsized_stream = [0x10, 0x01, 0x02];
        let obus: Vec<&[u8]> = Av1ObuIterator::new(&unsized_stream).collect();
        assert_eq!(obus, vec![&unsized_stream[..]]);

        // Truncated sized OBU stops iteration cleanly
        let truncated = [0x0A, 0x05, 0x01];
        let mut bad_iter = Av1ObuIterator::new(&truncated);
        assert_eq!(bad_iter.next(), None);
    }
}
