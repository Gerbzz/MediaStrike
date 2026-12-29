//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/libasf.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/asf/libasf.h` (videolan/vlc)
//! - Copyright (C) 2001-2004, 2011 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the Advanced Systems Format (ASF) object hierarchy, GUID and
//! Microsoft FILETIME (`Msftime`) helper types, stream/codec/metadata structures,
//! and safe object-tree traversal utilities (`asf_count_object`, `asf_find_object`).

use crate::prelude::*;

/// Maximum valid ASF stream number (`ASF_MAX_STREAMNUMBER`, 7-bit stream ID).
pub const ASF_MAX_STREAMNUMBER: usize = 127;

/// Size in bytes of the common ASF object header: 16-byte GUID + 8-byte LE size.
pub const ASF_OBJECT_COMMON_SIZE: usize = 24;

/// File Properties `flags` bit indicating a live/broadcast stream.
pub const ASF_FILE_PROPERTIES_BROADCAST: u32 = 0x01;

/// File Properties `flags` bit indicating a seekable file.
pub const ASF_FILE_PROPERTIES_SEEKABLE: u32 = 0x02;

/// Stream Properties `flags` bit indicating encrypted content.
pub const ASF_STREAM_PROPERTIES_ENCRYPTED: u16 = 0x8000;

/// Codec list entry type: video codec (`ASF_CODEC_TYPE_VIDEO`).
pub const ASF_CODEC_TYPE_VIDEO: u16 = 0x0001;
/// Codec list entry type: audio codec (`ASF_CODEC_TYPE_AUDIO`).
pub const ASF_CODEC_TYPE_AUDIO: u16 = 0x0002;
/// Codec list entry type: unknown codec (`ASF_CODEC_TYPE_UNKNOWN`).
pub const ASF_CODEC_TYPE_UNKNOWN: u16 = 0xffff;

/// Payload extension video-frame flag: starts a new frame.
pub const ASF_EXTENSION_VIDEOFRAME_NEWFRAME: u8 = 0x08;
/// Payload extension video-frame flag: keyframe / I-frame.
pub const ASF_EXTENSION_VIDEOFRAME_IFRAME: u8 = 0x01;
/// Payload extension video-frame type bitmask.
pub const ASF_EXTENSION_VIDEOFRAME_TYPE_MASK: u8 = 0x07;

/// Maximum mutual exclusion type discriminant (`ASF_MAX_EXCLUSION_TYPE`).
pub const ASF_MAX_EXCLUSION_TYPE: u32 = 2;

/// Microsoft 100-nanosecond time interval (`msftime_t` from `vlc_tick.h`).
pub type Msftime = i64;

/// Number of `Msftime` ticks (100 ns units) per second.
pub const MSFTIME_PER_SEC: Msftime = 10_000_000;

/// Number of `Msftime` ticks (100 ns units) per millisecond.
pub const MSFTIME_PER_MS: Msftime = 10_000;

/// Converts `Msftime` (100 ns units) to `VlcTick` (microseconds when `CLOCK_FREQ == 1_000_000`).
pub const fn vlc_tick_from_msftime(msft: Msftime) -> VlcTick {
    msft / (MSFTIME_PER_SEC / CLOCK_FREQ)
}

/// Converts `VlcTick` to `Msftime` (100 ns units).
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> Msftime {
    tick.saturating_mul(MSFTIME_PER_SEC / CLOCK_FREQ)
}

/// Windows/ASF 128-bit GUID (`vlc_guid_t` / `GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    /// Creates a new `VlcGuid` from its canonical components.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parses a 16-byte little-endian ASF GUID.
    pub fn from_le_bytes(bytes: &[u8; 16]) -> Self {
        Self {
            data1: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
            data2: u16::from_le_bytes([bytes[4], bytes[5]]),
            data3: u16::from_le_bytes([bytes[6], bytes[7]]),
            data4: [
                bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14],
                bytes[15],
            ],
        }
    }

    /// Serializes this GUID to 16 little-endian bytes.
    pub fn to_le_bytes(self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0], d1[1], d1[2], d1[3], d2[0], d2[1], d3[0], d3[1], self.data4[0], self.data4[1],
            self.data4[2], self.data4[3], self.data4[4], self.data4[5], self.data4[6],
            self.data4[7],
        ]
    }
}

/// Common header and child-tree container shared by all ASF objects (`ASF_OBJECT_COMMON`).
///
/// Replaces C's intrusive `p_father` / `p_first` / `p_last` / `p_next` raw pointers
/// with an owned `children: Vec<AsfObject>` hierarchy.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectCommon {
    pub i_type: i32,
    pub i_level: u32,
    pub i_object_id: VlcGuid,
    pub i_object_size: u64,
    pub i_object_pos: u64,
    pub children: Vec<AsfObject>,
}

impl AsfObjectCommon {
    /// Parses the 24-byte ASF object header (`i_object_id` + `i_object_size`) at `pos`.
    pub fn parse_header(buf: &[u8], pos: u64, level: u32, object_type: i32) -> VlcResult<Self> {
        if buf.len() < ASF_OBJECT_COMMON_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "ASF object header requires {} bytes, got {}",
                ASF_OBJECT_COMMON_SIZE,
                buf.len()
            )));
        }
        let guid_bytes: [u8; 16] = buf[0..16]
            .try_into()
            .map_err(|_| VlcError::Generic("failed to slice ASF GUID".into()))?;
        let size_bytes: [u8; 8] = buf[16..24]
            .try_into()
            .map_err(|_| VlcError::Generic("failed to slice ASF size".into()))?;
        let size = u64::from_le_bytes(size_bytes);
        if size < ASF_OBJECT_COMMON_SIZE as u64 {
            return Err(VlcError::InvalidArg(format!(
                "ASF object size {size} smaller than common header ({ASF_OBJECT_COMMON_SIZE})"
            )));
        }
        Ok(Self {
            i_type: object_type,
            i_level: level,
            i_object_id: VlcGuid::from_le_bytes(&guid_bytes),
            i_object_size: size,
            i_object_pos: pos,
            children: Vec::new(),
        })
    }

    /// Appends a child ASF object to this object's children list.
    pub fn push_child(&mut self, child: AsfObject) {
        self.children.push(child);
    }

    /// Counts direct children whose `i_object_id` matches `guid` (`ASF_CountObject`).
    pub fn count_object(&self, guid: &VlcGuid) -> usize {
        asf_count_object(self, guid)
    }

    /// Returns the `number`-th (0-indexed) direct child matching `guid` (`ASF_FindObject`).
    pub fn find_object(&self, guid: &VlcGuid, number: usize) -> Option<&AsfObject> {
        asf_find_object(self, guid, number)
    }

    /// Mutable counterpart to `find_object`.
    pub fn find_object_mut(&mut self, guid: &VlcGuid, number: usize) -> Option<&mut AsfObject> {
        asf_find_object_mut(self, guid, number)
    }
}

/// Simple index entry (`asf_index_entry_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AsfIndexEntry {
    pub i_packet_number: u32,
    pub i_packet_count: u16,
}

/// High-level ASF Header Object (`asf_object_header_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectHeader {
    pub common: AsfObjectCommon,
    pub i_sub_object_count: u32,
    /// Reserved byte 1 (usually `0x01`, safely ignored).
    pub i_reserved1: u8,
    /// Reserved byte 2 (must be `0x02` in valid ASF headers).
    pub i_reserved2: u8,
}

/// High-level ASF Data Object (`asf_object_data_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectData {
    pub common: AsfObjectCommon,
    pub i_file_id: VlcGuid,
    pub i_total_data_packets: u64,
    pub i_reserved: u16,
}

/// High-level ASF Simple Index Object (`asf_object_index_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectIndex {
    pub common: AsfObjectCommon,
    pub i_file_id: VlcGuid,
    pub i_index_entry_time_interval: Msftime,
    pub i_max_packet_count: u32,
    pub i_index_entry_count: u32,
    pub index_entry: Vec<AsfIndexEntry>,
}

/// ASF File Properties Object (`asf_object_file_properties_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectFileProperties {
    pub common: AsfObjectCommon,
    pub i_file_id: VlcGuid,
    pub i_file_size: u64,
    pub i_creation_date: u64,
    pub i_data_packets_count: u64,
    pub i_play_duration: Msftime,
    pub i_send_duration: Msftime,
    pub i_preroll: VlcTick,
    pub i_flags: u32,
    pub i_min_data_packet_size: u32,
    pub i_max_data_packet_size: u32,
    pub i_max_bitrate: u32,
}

impl AsfObjectFileProperties {
    /// Returns `true` if `ASF_FILE_PROPERTIES_BROADCAST` is set in `i_flags`.
    pub const fn is_broadcast(&self) -> bool {
        (self.i_flags & ASF_FILE_PROPERTIES_BROADCAST) != 0
    }

    /// Returns `true` if `ASF_FILE_PROPERTIES_SEEKABLE` is set in `i_flags`.
    pub const fn is_seekable(&self) -> bool {
        (self.i_flags & ASF_FILE_PROPERTIES_SEEKABLE) != 0
    }
}

/// ASF Stream Properties Object (`asf_object_stream_properties_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectStreamProperties {
    pub common: AsfObjectCommon,
    pub i_stream_type: VlcGuid,
    pub i_error_correction_type: VlcGuid,
    pub i_time_offset: Msftime,
    pub i_type_specific_data_length: u32,
    pub i_error_correction_data_length: u32,
    pub i_flags: u16,
    /// Extracted 7-bit stream number (`i_flags & 0x7f`).
    pub i_stream_number: u8,
    pub i_reserved: u32,
    pub type_specific_data: Vec<u8>,
    pub error_correction_data: Vec<u8>,
}

impl AsfObjectStreamProperties {
    /// Extracts the 7-bit stream number from raw ASF stream flags.
    pub const fn stream_number_from_flags(flags: u16) -> u8 {
        (flags & (ASF_MAX_STREAMNUMBER as u16)) as u8
    }

    /// Returns `true` if `ASF_STREAM_PROPERTIES_ENCRYPTED` is set in `i_flags`.
    pub const fn is_encrypted(&self) -> bool {
        (self.i_flags & ASF_STREAM_PROPERTIES_ENCRYPTED) != 0
    }
}

/// ASF Header Extension Object (`asf_object_header_extension_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectHeaderExtension {
    pub common: AsfObjectCommon,
    pub i_reserved1: VlcGuid,
    pub i_reserved2: u16,
    pub i_header_extension_size: u32,
    pub header_extension_data: Vec<u8>,
}

/// Metadata record value type (`ASF_METADATA_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u16)]
pub enum AsfMetadataType {
    #[default]
    String = 0,
    Byte = 1,
    Bool = 2,
    Dword = 3,
    Qword = 4,
    Word = 5,
}

impl TryFrom<u16> for AsfMetadataType {
    type Error = VlcError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::String),
            1 => Ok(Self::Byte),
            2 => Ok(Self::Bool),
            3 => Ok(Self::Dword),
            4 => Ok(Self::Qword),
            5 => Ok(Self::Word),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown ASF metadata type: {value}"
            ))),
        }
    }
}

pub const ASF_METADATA_TYPE_STRING: u16 = AsfMetadataType::String as u16;
pub const ASF_METADATA_TYPE_BYTE: u16 = AsfMetadataType::Byte as u16;
pub const ASF_METADATA_TYPE_BOOL: u16 = AsfMetadataType::Bool as u16;
pub const ASF_METADATA_TYPE_DWORD: u16 = AsfMetadataType::Dword as u16;
pub const ASF_METADATA_TYPE_QWORD: u16 = AsfMetadataType::Qword as u16;
pub const ASF_METADATA_TYPE_WORD: u16 = AsfMetadataType::Word as u16;

/// Single entry inside an ASF Metadata Object (`asf_metadata_record_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfMetadataRecord {
    pub i_stream: u16,
    pub i_type: u16,
    pub name: Option<String>,
    pub i_val: u64,
    pub i_data: u16,
    pub data: Vec<u8>,
}

/// ASF Metadata Object (`asf_object_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectMetadata {
    pub common: AsfObjectCommon,
    pub i_record_entries_count: u32,
    pub record: Vec<AsfMetadataRecord>,
}

/// ASF Content Description Object (`asf_object_content_description_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectContentDescription {
    pub common: AsfObjectCommon,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub description: Option<String>,
    pub rating: Option<String>,
}

/// Entry inside an ASF Codec List Object (`asf_codec_entry_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfCodecEntry {
    pub i_type: u16,
    pub name: Option<String>,
    pub description: Option<String>,
    pub i_information_length: u16,
    pub information: Vec<u8>,
}

/// ASF Codec List Object (`asf_object_codec_list_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectCodecList {
    pub common: AsfObjectCommon,
    pub i_reserved: VlcGuid,
    pub codecs: Vec<AsfCodecEntry>,
}

/// Single marker inside an ASF Marker Object (`asf_marker_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfMarker {
    pub i_offset: u64,
    pub i_presentation_time: u64,
    pub i_entry_length: u16,
    pub i_send_time: u32,
    pub i_flags: u32,
    pub i_marker_description_length: u32,
    pub marker_description: Option<String>,
}

/// ASF Marker Object (`asf_object_marker_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectMarker {
    pub common: AsfObjectCommon,
    pub i_reserved1: VlcGuid,
    pub i_count: u32,
    pub i_reserved2: u16,
    pub name: Option<String>,
    pub marker: Vec<AsfMarker>,
}

/// ASF Language List Object (`asf_object_language_list_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectLanguageList {
    pub common: AsfObjectCommon,
    pub i_language: u16,
    pub languages: Vec<String>,
}

/// Per-stream average bitrate entry inside `AsfObjectStreamBitrateProperties`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AsfStreamBitrateEntry {
    pub i_stream_number: u8,
    pub i_avg_bitrate: u32,
}

/// ASF Stream Bitrate Properties Object (`asf_object_stream_bitrate_properties_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AsfObjectStreamBitrateProperties {
    pub common: AsfObjectCommon,
    pub i_bitrate: u16,
    pub bitrate: [AsfStreamBitrateEntry; ASF_MAX_STREAMNUMBER + 1],
}

impl Default for AsfObjectStreamBitrateProperties {
    fn default() -> Self {
        Self {
            common: AsfObjectCommon::default(),
            i_bitrate: 0,
            bitrate: [AsfStreamBitrateEntry::default(); ASF_MAX_STREAMNUMBER + 1],
        }
    }
}

impl AsfObjectStreamBitrateProperties {
    /// Returns the populated prefix of `bitrate` bounded by `i_bitrate` and array length.
    pub fn active_bitrates(&self) -> &[AsfStreamBitrateEntry] {
        let count = (self.i_bitrate as usize).min(self.bitrate.len());
        &self.bitrate[..count]
    }
}

/// Timecode index entry (`asf_timecode_entry_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AsfTimecodeEntry {
    pub i_packet_number: u32,
    /// Presentation time in milliseconds.
    pub i_timecode: u32,
}

/// ASF Timecode Index Object (`asf_object_timecode_index_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectTimecodeIndex {
    pub common: AsfObjectCommon,
    pub i_index_entry_time_interval: u32,
    pub i_max_packet_count: u32,
    pub i_index_entry_count: u32,
    pub timecode_entry: Vec<AsfTimecodeEntry>,
}

/// ASF Timecode Index Parameters Object (`asf_object_timecode_index_parameters_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectTimecodeIndexParameters {
    pub common: AsfObjectCommon,
    pub i_index_entry_time_interval: u32,
    pub i_max_packet_count: u32,
    pub i_index_entry_count: u32,
}

/// Payload extension system descriptor (`asf_payload_extension_system_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfPayloadExtensionSystem {
    pub i_extension_id: VlcGuid,
    pub i_data_size: u16,
    pub i_info_length: u32,
    pub info: Vec<u8>,
}

/// ASF Extended Stream Properties Object (`asf_object_extended_stream_properties_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectExtendedStreamProperties {
    pub common: AsfObjectCommon,
    pub i_start_time: u64,
    pub i_end_time: u64,
    pub i_data_bitrate: u32,
    pub i_buffer_size: u32,
    pub i_initial_buffer_fullness: u32,
    pub i_alternate_data_bitrate: u32,
    pub i_alternate_buffer_size: u32,
    pub i_alternate_initial_buffer_fullness: u32,
    pub i_maximum_object_size: u32,
    pub i_flags: u32,
    pub i_stream_number: u16,
    pub i_language_index: u16,
    pub i_average_time_per_frame: Msftime,
    pub i_stream_name_count: u16,
    pub i_payload_extension_system_count: u16,
    pub ext: Vec<AsfPayloadExtensionSystem>,
    pub stream_name_language: Vec<u16>,
    pub stream_names: Vec<String>,
    pub stream_properties: Option<Box<AsfObjectStreamProperties>>,
}

/// Mutual exclusion kind (`asf_exclusion_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AsfExclusionType {
    Language = ASF_MAX_EXCLUSION_TYPE,
    Bitrate = 1,
    #[default]
    Unknown = 0,
}

impl From<u32> for AsfExclusionType {
    fn from(value: u32) -> Self {
        match value {
            ASF_MAX_EXCLUSION_TYPE => Self::Language,
            1 => Self::Bitrate,
            _ => Self::Unknown,
        }
    }
}

/// ASF Advanced Mutual Exclusion Object (`asf_object_advanced_mutual_exclusion_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectAdvancedMutualExclusion {
    pub common: AsfObjectCommon,
    pub exclusion_type: AsfExclusionType,
    pub i_stream_number_count: u16,
    pub stream_numbers: Vec<u16>,
}

/// ASF Stream Prioritization Object (`asf_object_stream_prioritization_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectStreamPrioritization {
    pub common: AsfObjectCommon,
    pub i_priority_count: u16,
    pub priority_flags: Vec<u16>,
    pub priority_stream_numbers: Vec<u16>,
}

/// ASF Bitrate Mutual Exclusion Object (`asf_object_bitrate_mutual_exclusion_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectBitrateMutualExclusion {
    pub common: AsfObjectCommon,
    pub exclusion_type: AsfExclusionType,
    pub i_stream_number_count: u16,
    pub stream_numbers: Vec<u16>,
}

/// ASF Extended Content Description Object (`asf_object_extended_content_description_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectExtendedContentDescription {
    pub common: AsfObjectCommon,
    pub i_count: u16,
    pub names: Vec<String>,
    pub values: Vec<String>,
}

/// Special root container object (`asf_object_root_t`).
///
/// Direct child objects (Header, Data, Index, Timecode Index) live in `common.children`.
/// Typed accessors locate the well-known child and grandchild objects safely without
/// raw interior pointers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AsfObjectRoot {
    pub common: AsfObjectCommon,
}

impl AsfObjectRoot {
    /// Returns the first `AsfObjectHeader` child if present.
    pub fn header(&self) -> Option<&AsfObjectHeader> {
        self.common.children.iter().find_map(|obj| match obj {
            AsfObject::Header(h) => Some(h),
            _ => None,
        })
    }

    /// Returns the first `AsfObjectData` child if present.
    pub fn data(&self) -> Option<&AsfObjectData> {
        self.common.children.iter().find_map(|obj| match obj {
            AsfObject::Data(d) => Some(d),
            _ => None,
        })
    }

    /// Returns the first `AsfObjectIndex` child if present.
    pub fn index(&self) -> Option<&AsfObjectIndex> {
        self.common.children.iter().find_map(|obj| match obj {
            AsfObject::Index(i) => Some(i),
            _ => None,
        })
    }

    /// Returns the first `AsfObjectTimecodeIndex` child if present.
    pub fn timecode_index(&self) -> Option<&AsfObjectTimecodeIndex> {
        self.common.children.iter().find_map(|obj| match obj {
            AsfObject::TimecodeIndex(t) => Some(t),
            _ => None,
        })
    }

    /// Returns the `AsfObjectFileProperties` inside the header object if present.
    pub fn file_properties(&self) -> Option<&AsfObjectFileProperties> {
        self.header()?
            .common
            .children
            .iter()
            .find_map(|obj| match obj {
                AsfObject::FileProperties(fp) => Some(fp),
                _ => None,
            })
    }

    /// Returns the `AsfObjectHeaderExtension` inside the header object if present.
    pub fn header_extension(&self) -> Option<&AsfObjectHeaderExtension> {
        self.header()?
            .common
            .children
            .iter()
            .find_map(|obj| match obj {
                AsfObject::HeaderExtension(he) => Some(he),
                _ => None,
            })
    }

    /// Returns the `AsfObjectMetadata` inside the header extension object if present.
    pub fn metadata(&self) -> Option<&AsfObjectMetadata> {
        self.header_extension()?
            .common
            .children
            .iter()
            .find_map(|obj| match obj {
                AsfObject::Metadata(m) => Some(m),
                _ => None,
            })
    }

    /// Returns the `AsfObjectTimecodeIndexParameters` inside the header extension object if present.
    pub fn timecode_index_parameters(&self) -> Option<&AsfObjectTimecodeIndexParameters> {
        self.header_extension()?
            .common
            .children
            .iter()
            .find_map(|obj| match obj {
                AsfObject::TimecodeIndexParameters(tip) => Some(tip),
                _ => None,
            })
    }
}

/// Tagged union of all ASF object types (`asf_object_t` / `union asf_object_u`).
#[derive(Debug, Clone, PartialEq)]
pub enum AsfObject {
    Common(AsfObjectCommon),
    Header(AsfObjectHeader),
    Data(AsfObjectData),
    Index(AsfObjectIndex),
    Root(AsfObjectRoot),
    FileProperties(AsfObjectFileProperties),
    StreamProperties(AsfObjectStreamProperties),
    HeaderExtension(AsfObjectHeaderExtension),
    Metadata(AsfObjectMetadata),
    CodecList(AsfObjectCodecList),
    Marker(AsfObjectMarker),
    LanguageList(AsfObjectLanguageList),
    StreamBitrate(AsfObjectStreamBitrateProperties),
    ExtStream(AsfObjectExtendedStreamProperties),
    ContentDescription(AsfObjectContentDescription),
    AdvancedMutualExclusion(AsfObjectAdvancedMutualExclusion),
    StreamPrioritization(AsfObjectStreamPrioritization),
    BitrateMutualExclusion(AsfObjectBitrateMutualExclusion),
    ExtendedContentDescription(AsfObjectExtendedContentDescription),
    TimecodeIndex(AsfObjectTimecodeIndex),
    TimecodeIndexParameters(AsfObjectTimecodeIndexParameters),
}

impl Default for AsfObject {
    fn default() -> Self {
        Self::Common(AsfObjectCommon::default())
    }
}

impl AsfObject {
    /// Returns a shared reference to the common ASF object header/tree fields.
    pub fn common(&self) -> &AsfObjectCommon {
        match self {
            Self::Common(o) => o,
            Self::Header(o) => &o.common,
            Self::Data(o) => &o.common,
            Self::Index(o) => &o.common,
            Self::Root(o) => &o.common,
            Self::FileProperties(o) => &o.common,
            Self::StreamProperties(o) => &o.common,
            Self::HeaderExtension(o) => &o.common,
            Self::Metadata(o) => &o.common,
            Self::CodecList(o) => &o.common,
            Self::Marker(o) => &o.common,
            Self::LanguageList(o) => &o.common,
            Self::StreamBitrate(o) => &o.common,
            Self::ExtStream(o) => &o.common,
            Self::ContentDescription(o) => &o.common,
            Self::AdvancedMutualExclusion(o) => &o.common,
            Self::StreamPrioritization(o) => &o.common,
            Self::BitrateMutualExclusion(o) => &o.common,
            Self::ExtendedContentDescription(o) => &o.common,
            Self::TimecodeIndex(o) => &o.common,
            Self::TimecodeIndexParameters(o) => &o.common,
        }
    }

    /// Returns a mutable reference to the common ASF object header/tree fields.
    pub fn common_mut(&mut self) -> &mut AsfObjectCommon {
        match self {
            Self::Common(o) => o,
            Self::Header(o) => &mut o.common,
            Self::Data(o) => &mut o.common,
            Self::Index(o) => &mut o.common,
            Self::Root(o) => &mut o.common,
            Self::FileProperties(o) => &mut o.common,
            Self::StreamProperties(o) => &mut o.common,
            Self::HeaderExtension(o) => &mut o.common,
            Self::Metadata(o) => &mut o.common,
            Self::CodecList(o) => &mut o.common,
            Self::Marker(o) => &mut o.common,
            Self::LanguageList(o) => &mut o.common,
            Self::StreamBitrate(o) => &mut o.common,
            Self::ExtStream(o) => &mut o.common,
            Self::ContentDescription(o) => &mut o.common,
            Self::AdvancedMutualExclusion(o) => &mut o.common,
            Self::StreamPrioritization(o) => &mut o.common,
            Self::BitrateMutualExclusion(o) => &mut o.common,
            Self::ExtendedContentDescription(o) => &mut o.common,
            Self::TimecodeIndex(o) => &mut o.common,
            Self::TimecodeIndexParameters(o) => &mut o.common,
        }
    }

    /// Counts direct child objects matching `guid` (`ASF_CountObject`).
    pub fn count_object(&self, guid: &VlcGuid) -> usize {
        asf_count_object(self.common(), guid)
    }

    /// Finds the `number`-th (0-indexed) direct child object matching `guid` (`ASF_FindObject`).
    pub fn find_object(&self, guid: &VlcGuid, number: usize) -> Option<&AsfObject> {
        asf_find_object(self.common(), guid, number)
    }

    /// Mutable counterpart to `find_object`.
    pub fn find_object_mut(&mut self, guid: &VlcGuid, number: usize) -> Option<&mut AsfObject> {
        asf_find_object_mut(self.common_mut(), guid, number)
    }
}

/// Counts direct children of `obj` whose `i_object_id` equals `guid` (`ASF_CountObject`).
pub fn asf_count_object(obj: &AsfObjectCommon, guid: &VlcGuid) -> usize {
    obj.children
        .iter()
        .filter(|child| &child.common().i_object_id == guid)
        .count()
}

/// Returns the `number`-th (0-indexed) direct child of `obj` matching `guid` (`ASF_FindObject`).
pub fn asf_find_object<'a>(
    obj: &'a AsfObjectCommon,
    guid: &VlcGuid,
    number: usize,
) -> Option<&'a AsfObject> {
    obj.children
        .iter()
        .filter(|child| &child.common().i_object_id == guid)
        .nth(number)
}

/// Mutable counterpart to `asf_find_object`.
pub fn asf_find_object_mut<'a>(
    obj: &'a mut AsfObjectCommon,
    guid: &VlcGuid,
    number: usize,
) -> Option<&'a mut AsfObject> {
    obj.children
        .iter_mut()
        .filter(|child| &child.common().i_object_id == guid)
        .nth(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER_GUID: VlcGuid =
        VlcGuid::new(0x75B22630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
    const STREAM_PROPS_GUID: VlcGuid =
        VlcGuid::new(0xB7DC0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
    const FILE_PROPS_GUID: VlcGuid =
        VlcGuid::new(0x8cabdca1, 0xa947, 0x11cf, [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

    #[test]
    fn test_guid_and_common_header_parse() {
        let mut buf = [0u8; ASF_OBJECT_COMMON_SIZE];
        buf[..16].copy_from_slice(&HEADER_GUID.to_le_bytes());
        buf[16..24].copy_from_slice(&128u64.to_le_bytes());

        let common = AsfObjectCommon::parse_header(&buf, 0, 1, 2).expect("valid header");
        assert_eq!(common.i_object_id, HEADER_GUID);
        assert_eq!(common.i_object_size, 128);
        assert_eq!(common.i_object_pos, 0);
        assert_eq!(common.i_level, 1);

        // Too-small buffer or size < ASF_OBJECT_COMMON_SIZE must error.
        assert!(AsfObjectCommon::parse_header(&buf[..10], 0, 0, 0).is_err());
        buf[16..24].copy_from_slice(&23u64.to_le_bytes());
        assert!(AsfObjectCommon::parse_header(&buf, 0, 0, 0).is_err());
    }

    #[test]
    fn test_count_and_find_object_tree() {
        let mut root = AsfObjectRoot::default();
        let mut hdr = AsfObjectHeader {
            common: AsfObjectCommon {
                i_object_id: HEADER_GUID,
                i_object_size: 200,
                ..Default::default()
            },
            i_sub_object_count: 3,
            i_reserved1: 0x01,
            i_reserved2: 0x02,
        };

        hdr.common.push_child(AsfObject::FileProperties(AsfObjectFileProperties {
            common: AsfObjectCommon {
                i_object_id: FILE_PROPS_GUID,
                i_object_size: 104,
                ..Default::default()
            },
            i_flags: ASF_FILE_PROPERTIES_SEEKABLE,
            ..Default::default()
        }));

        for idx in 1..=2u8 {
            hdr.common.push_child(AsfObject::StreamProperties(AsfObjectStreamProperties {
                common: AsfObjectCommon {
                    i_object_id: STREAM_PROPS_GUID,
                    i_object_size: 78,
                    ..Default::default()
                },
                i_flags: u16::from(idx) | ASF_STREAM_PROPERTIES_ENCRYPTED,
                i_stream_number: idx,
                ..Default::default()
            }));
        }

        root.common.push_child(AsfObject::Header(hdr));

        let header = root.header().expect("header present");
        assert_eq!(header.common.count_object(&STREAM_PROPS_GUID), 2);
        assert_eq!(header.common.count_object(&FILE_PROPS_GUID), 1);
        assert!(header.common.find_object(&STREAM_PROPS_GUID, 2).is_none());

        let second_stream = match header.common.find_object(&STREAM_PROPS_GUID, 1) {
            Some(AsfObject::StreamProperties(sp)) => sp,
            other => panic!("expected StreamProperties, got {other:?}"),
        };
        assert_eq!(second_stream.i_stream_number, 2);
        assert!(second_stream.is_encrypted());
        assert!(root.file_properties().expect("fp present").is_seekable());
        assert!(!root.file_properties().expect("fp present").is_broadcast());
    }

    #[test]
    fn test_enums_conversions_and_bitrate_bounds() {
        assert_eq!(vlc_tick_from_msftime(MSFTIME_PER_SEC), CLOCK_FREQ);
        assert_eq!(msftime_from_vlc_tick(vlc_tick_from_ms(250)), 250 * MSFTIME_PER_MS);

        assert_eq!(AsfMetadataType::try_from(ASF_METADATA_TYPE_DWORD), Ok(AsfMetadataType::Dword));
        assert!(AsfMetadataType::try_from(99).is_err());

        assert_eq!(AsfExclusionType::from(ASF_MAX_EXCLUSION_TYPE), AsfExclusionType::Language);
        assert_eq!(AsfExclusionType::from(1), AsfExclusionType::Bitrate);
        assert_eq!(AsfExclusionType::from(42), AsfExclusionType::Unknown);

        assert_eq!(
            AsfObjectStreamProperties::stream_number_from_flags(0x807f),
            ASF_MAX_STREAMNUMBER as u8
        );

        let mut sbp = AsfObjectStreamBitrateProperties {
            i_bitrate: 2,
            ..Default::default()
        };
        sbp.bitrate[0] = AsfStreamBitrateEntry {
            i_stream_number: 1,
            i_avg_bitrate: 128_000,
        };
        sbp.bitrate[1] = AsfStreamBitrateEntry {
            i_stream_number: 2,
            i_avg_bitrate: 1_500_000,
        };
        assert_eq!(sbp.active_bitrates().len(), 2);
        assert_eq!(sbp.active_bitrates()[1].i_avg_bitrate, 1_500_000);
    }
}
