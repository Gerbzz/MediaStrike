//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/libasf.c`
//! (along with supporting definitions from `modules/demux/asf/libasf.h` and
//! `modules/demux/asf/libasf_guid.h`).
//!
//! # Upstream Provenance
//! - Source: `modules/demux/asf/libasf.c` (VideoLAN / VLC)
//! - Original Copyright © 2001-2004, 2006-2008, 2011 VLC authors and VideoLAN
//! - Original Authors: Laurent Aimar, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later compatible.

use std::fmt;
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms};

/// Maximum recursion depth when parsing nested ASF objects (`ASF_MAX_DEPTH`).
pub const ASF_MAX_DEPTH: usize = 32;

/// Maximum valid ASF stream number (`ASF_MAX_STREAMNUMBER`).
pub const ASF_MAX_STREAMNUMBER: usize = 127;

/// Common ASF object header size: 16-byte GUID + 8-byte little-endian size (`ASF_OBJECT_COMMON_SIZE`).
pub const ASF_OBJECT_COMMON_SIZE: usize = 24;

/// File properties flag: broadcast stream (`ASF_FILE_PROPERTIES_BROADCAST`).
pub const ASF_FILE_PROPERTIES_BROADCAST: u32 = 0x01;

/// File properties flag: seekable stream (`ASF_FILE_PROPERTIES_SEEKABLE`).
pub const ASF_FILE_PROPERTIES_SEEKABLE: u32 = 0x02;

/// Stream properties flag: stream is encrypted (`ASF_STREAM_PROPERTIES_ENCRYPTED`).
pub const ASF_STREAM_PROPERTIES_ENCRYPTED: u16 = 0x8000;

/// Codec list entry type: video (`ASF_CODEC_TYPE_VIDEO`).
pub const ASF_CODEC_TYPE_VIDEO: u16 = 0x0001;

/// Codec list entry type: audio (`ASF_CODEC_TYPE_AUDIO`).
pub const ASF_CODEC_TYPE_AUDIO: u16 = 0x0002;

/// Codec list entry type: unknown (`ASF_CODEC_TYPE_UNKNOWN`).
pub const ASF_CODEC_TYPE_UNKNOWN: u16 = 0xffff;

/// Video frame payload extension flag: new frame (`ASF_EXTENSION_VIDEOFRAME_NEWFRAME`).
pub const ASF_EXTENSION_VIDEOFRAME_NEWFRAME: u8 = 0x08;

/// Video frame payload extension flag: keyframe/I-frame (`ASF_EXTENSION_VIDEOFRAME_IFRAME`).
pub const ASF_EXTENSION_VIDEOFRAME_IFRAME: u8 = 0x01;

/// Video frame payload extension frame type mask (`ASF_EXTENSION_VIDEOFRAME_TYPE_MASK`).
pub const ASF_EXTENSION_VIDEOFRAME_TYPE_MASK: u8 = 0x07;

/// Metadata value type: UTF-16LE string (`ASF_METADATA_TYPE_STRING`).
pub const ASF_METADATA_TYPE_STRING: u16 = 0;

/// Metadata value type: raw bytes (`ASF_METADATA_TYPE_BYTE`).
pub const ASF_METADATA_TYPE_BYTE: u16 = 1;

/// Metadata value type: boolean (`ASF_METADATA_TYPE_BOOL`).
pub const ASF_METADATA_TYPE_BOOL: u16 = 2;

/// Metadata value type: 32-bit unsigned integer (`ASF_METADATA_TYPE_DWORD`).
pub const ASF_METADATA_TYPE_DWORD: u16 = 3;

/// Metadata value type: 64-bit unsigned integer (`ASF_METADATA_TYPE_QWORD`).
pub const ASF_METADATA_TYPE_QWORD: u16 = 4;

/// Metadata value type: 16-bit unsigned integer (`ASF_METADATA_TYPE_WORD`).
pub const ASF_METADATA_TYPE_WORD: u16 = 5;

/// Maximum mutual exclusion type enum value (`ASF_MAX_EXCLUSION_TYPE`).
pub const ASF_MAX_EXCLUSION_TYPE: u8 = 2;

/// Microsoft 100-nanosecond FILETIME / ASF time duration unit (`msftime_t`).
pub type MsfTime = u64;

/// VLC GUID (`vlc_guid_t`), stored in mixed-endian Microsoft GUID layout on disk.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parse a GUID from 16 bytes in ASF little-endian wire format (`ASF_GetGUID`).
    pub fn from_le_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 16 {
            return None;
        }
        let data1 = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let data2 = u16::from_le_bytes([data[4], data[5]]);
        let data3 = u16::from_le_bytes([data[6], data[7]]);
        let mut data4 = [0u8; 8];
        data4.copy_from_slice(&data[8..16]);
        Some(Self {
            data1,
            data2,
            data3,
            data4,
        })
    }

    /// Encode this GUID into 16 bytes in ASF little-endian wire format.
    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }
}

impl fmt::Debug for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

/// Compare two GUIDs for equality (`guidcmp`).
pub fn guidcmp(a: &VlcGuid, b: &VlcGuid) -> bool {
    a == b
}

// ============================================================================
// Standard ASF & VLC GUID constants (from `libasf_guid.h`)
// ============================================================================

pub const ASF_OBJECT_NULL_GUID: VlcGuid =
    VlcGuid::new(0x0000_0000, 0x0000, 0x0000, [0x00; 8]);

pub const VLC_OBJECT_ROOT_GUID: VlcGuid = VlcGuid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0x56, 0x4C, 0x43, 0x52, 0x4F, 0x4F, 0x54, 0x00],
);

pub const ASF_OBJECT_HEADER_GUID: VlcGuid = VlcGuid::new(
    0x75B2_2630,
    0x668E,
    0x11CF,
    [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C],
);

pub const ASF_OBJECT_DATA_GUID: VlcGuid = VlcGuid::new(
    0x75B2_2636,
    0x668E,
    0x11CF,
    [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C],
);

pub const ASF_OBJECT_SIMPLE_INDEX_GUID: VlcGuid = VlcGuid::new(
    0x3300_0890,
    0xE5B1,
    0x11CF,
    [0x89, 0xF4, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xCB],
);

pub const ASF_OBJECT_INDEX_GUID: VlcGuid = VlcGuid::new(
    0xD6E2_29D3,
    0x35DA,
    0x11D1,
    [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE],
);

pub const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x8cab_dca1,
    0xa947,
    0x11cf,
    [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

pub const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0xB7DC_0791,
    0xA9B7,
    0x11CF,
    [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

pub const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid = VlcGuid::new(
    0x5FBF_03B5,
    0xA92E,
    0x11CF,
    [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

pub const ASF_OBJECT_CODEC_LIST_GUID: VlcGuid = VlcGuid::new(
    0x86D1_5240,
    0x311D,
    0x11D0,
    [0xA3, 0xA4, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6],
);

pub const ASF_OBJECT_MARKER_GUID: VlcGuid = VlcGuid::new(
    0xF487_CD01,
    0xA951,
    0x11CF,
    [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65],
);

pub const ASF_OBJECT_CONTENT_DESCRIPTION_GUID: VlcGuid = VlcGuid::new(
    0x75B2_2633,
    0x668E,
    0x11CF,
    [0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c],
);

pub const ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION: VlcGuid = VlcGuid::new(
    0xD2D0_A440,
    0xE307,
    0x11D2,
    [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50],
);

pub const ASF_OBJECT_PADDING: VlcGuid = VlcGuid::new(
    0x1806_D474,
    0xCADF,
    0x4509,
    [0xA4, 0xBA, 0x9A, 0xAB, 0xCB, 0x96, 0xAA, 0xE8],
);

pub const ASF_OBJECT_ADVANCED_MUTUAL_EXCLUSION: VlcGuid = VlcGuid::new(
    0xA086_49CF,
    0x4775,
    0x4670,
    [0x8A, 0x16, 0x6E, 0x35, 0x35, 0x75, 0x66, 0xCD],
);

pub const ASF_OBJECT_STREAM_PRIORITIZATION: VlcGuid = VlcGuid::new(
    0xD4FE_D15B,
    0x88D3,
    0x454F,
    [0x81, 0xF0, 0xED, 0x5C, 0x45, 0x99, 0x9E, 0x24],
);

pub const ASF_OBJECT_METADATA_GUID: VlcGuid = VlcGuid::new(
    0xC5F8_CBEA,
    0x5BAF,
    0x4877,
    [0x84, 0x67, 0xAA, 0x8C, 0x44, 0xFA, 0x4C, 0xCA],
);

pub const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid = VlcGuid::new(
    0xF869_9E40,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

pub const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid = VlcGuid::new(
    0xbc19_efc0,
    0x5B4D,
    0x11CF,
    [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B],
);

pub const ASF_OBJECT_STREAM_TYPE_COMMAND: VlcGuid = VlcGuid::new(
    0x59DA_CFC0,
    0x59E6,
    0x11D0,
    [0xA3, 0xAC, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6],
);

pub const ASF_OBJECT_STREAM_TYPE_BINARY: VlcGuid = VlcGuid::new(
    0x3AFB_65E2,
    0x47EF,
    0x40F2,
    [0xAC, 0x2C, 0x70, 0xA9, 0x0D, 0x71, 0xD3, 0x43],
);

pub const ASF_OBJECT_TIMECODE_INDEX_GUID: VlcGuid = VlcGuid::new(
    0x3CB7_3FD0,
    0x0C4A,
    0x4803,
    [0x95, 0x3D, 0xED, 0xF7, 0xB6, 0x22, 0x8F, 0x0C],
);

pub const ASF_OBJECT_BITRATE_MUTUAL_EXCLUSION_GUID: VlcGuid = VlcGuid::new(
    0xD6E2_29DC,
    0x35DA,
    0x11D1,
    [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE],
);

pub const ASF_OBJECT_STREAM_BITRATE_PROPERTIES: VlcGuid = VlcGuid::new(
    0x7BF8_75CE,
    0x468D,
    0x11D1,
    [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2],
);

pub const ASF_OBJECT_CONTENT_ENCRYPTION_GUID: VlcGuid = VlcGuid::new(
    0x2211_B3FB,
    0xBD23,
    0x11D2,
    [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E],
);

pub const ASF_OBJECT_EXTENDED_CONTENT_ENCRYPTION_GUID: VlcGuid = VlcGuid::new(
    0x298A_E614,
    0x2622,
    0x4C17,
    [0xB9, 0x35, 0xDA, 0xE0, 0x7E, 0xE9, 0x28, 0x9C],
);

pub const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid = VlcGuid::new(
    0x14E6_A5CB,
    0xC672,
    0x4332,
    [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A],
);

pub const ASF_OBJECT_LANGUAGE_LIST: VlcGuid = VlcGuid::new(
    0x7C43_46A9,
    0xEFE0,
    0x4BFC,
    [0xB2, 0x29, 0x39, 0x3E, 0xDE, 0x41, 0x5C, 0x85],
);

pub const ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID: VlcGuid = VlcGuid::new(
    0xF55E_496D,
    0x9797,
    0x4B5D,
    [0x8C, 0x8B, 0x60, 0x4D, 0xFE, 0x9B, 0xFB, 0x24],
);

pub const ASF_OBJECT_COMPATIBILITY_GUID: VlcGuid = VlcGuid::new(
    0x26F1_8B5D,
    0x4584,
    0x47EC,
    [0x9F, 0x5F, 0x0E, 0x65, 0x1F, 0x04, 0x52, 0xC9],
);

pub const ASF_OBJECT_ADVANCED_CONTENT_ENCRYPTION_GUID: VlcGuid = VlcGuid::new(
    0x4305_8533,
    0x6981,
    0x49E6,
    [0x9B, 0x74, 0xAD, 0x12, 0xCB, 0x86, 0xD5, 0x8C],
);

pub const ASF_GUID_MUTEX_LANGUAGE: VlcGuid = VlcGuid::new(
    0xD6E2_2A00,
    0x35DA,
    0x11D1,
    [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE],
);

pub const ASF_GUID_MUTEX_BITRATE: VlcGuid = VlcGuid::new(
    0xD6E2_2A01,
    0x35DA,
    0x11D1,
    [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE],
);

pub const NONASF_OBJECT_INDEX_PLACEHOLDER_GUID: VlcGuid = VlcGuid::new(
    0xD9AA_DE20,
    0x7C17,
    0x4F9C,
    [0xBC, 0x28, 0x85, 0x55, 0xDD, 0x98, 0xE2, 0xA2],
);

pub const NONASF_OBJECT_COMPATIBILITY: VlcGuid = VlcGuid::new(
    0x26F1_8B5D,
    0x4584,
    0x47EC,
    [0x9F, 0x5F, 0x0E, 0x65, 0x1F, 0x04, 0x52, 0xC9],
);

// ============================================================================
// Object Types & Data Structures (mirroring `libasf.h` / `libasf_guid.h`)
// ============================================================================

/// High-level ASF object classification (`enum` in `libasf_guid.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AsfObjectType {
    #[default]
    Null = 0,
    Root = 1,
    Header = 2,
    Data = 3,
    Index = 4,
    FileProperties = 5,
    StreamProperties = 6,
    HeaderExtension = 7,
    CodecList = 8,
    Marker = 9,
    ContentDescription = 10,
    Metadata = 11,
    Padding = 12,
    TimecodeIndex = 13,
    TimecodeIndexParameters = 14,
    Other = 15,
}

/// Mutual exclusion criterion (`asf_exclusion_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AsfExclusionType {
    #[default]
    Unknown = 0,
    Bitrate = 1,
    Language = ASF_MAX_EXCLUSION_TYPE,
}

/// Common fields present on every parsed ASF object (`asf_object_common_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsfObjectCommon {
    pub object_type: AsfObjectType,
    pub level: u32,
    pub object_id: VlcGuid,
    pub object_size: u64,
    pub object_pos: u64,
    pub children: Vec<AsfObject>,
}

/// Index entry (`asf_index_entry_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AsfIndexEntry {
    pub packet_number: u32,
    pub packet_count: u16,
}

/// ASF Header Object (`asf_object_header_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectHeader {
    pub sub_object_count: u32,
    pub reserved1: u8,
    pub reserved2: u8,
}

/// ASF Data Object (`asf_object_data_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectData {
    pub file_id: VlcGuid,
    pub total_data_packets: u64,
    pub reserved: u16,
}

/// ASF Simple Index Object (`asf_object_index_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectIndex {
    pub file_id: VlcGuid,
    pub index_entry_time_interval: MsfTime,
    pub max_packet_count: u32,
    pub index_entry_count: u32,
    pub index_entry: Vec<AsfIndexEntry>,
}

/// ASF File Properties Object (`asf_object_file_properties_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectFileProperties {
    pub file_id: VlcGuid,
    pub file_size: u64,
    pub creation_date: u64,
    pub data_packets_count: u64,
    pub play_duration: MsfTime,
    pub send_duration: MsfTime,
    pub preroll: VlcTick,
    pub flags: u32,
    pub min_data_packet_size: u32,
    pub max_data_packet_size: u32,
    pub max_bitrate: u32,
}

/// ASF Stream Properties Object (`asf_object_stream_properties_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectStreamProperties {
    pub stream_type: VlcGuid,
    pub error_correction_type: VlcGuid,
    pub time_offset: MsfTime,
    pub type_specific_data_length: u32,
    pub error_correction_data_length: u32,
    pub flags: u16,
    pub stream_number: u8,
    pub reserved: u32,
    pub type_specific_data: Vec<u8>,
    pub error_correction_data: Vec<u8>,
}

/// ASF Header Extension Object (`asf_object_header_extension_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectHeaderExtension {
    pub reserved1: VlcGuid,
    pub reserved2: u16,
    pub header_extension_size: u32,
    pub header_extension_data: Vec<u8>,
}

/// Single metadata record (`asf_metadata_record_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfMetadataRecord {
    pub stream: u16,
    pub record_type: u16,
    pub name: Option<String>,
    pub val: u64,
    pub data_len: u16,
    pub data: Vec<u8>,
    pub string_val: Option<String>,
}

/// ASF Metadata Object (`asf_object_metadata_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectMetadata {
    pub record_entries_count: u32,
    pub record: Vec<AsfMetadataRecord>,
}

/// ASF Content Description Object (`asf_object_content_description_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectContentDescription {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub description: Option<String>,
    pub rating: Option<String>,
}

/// ASF Codec List entry (`asf_codec_entry_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfCodecEntry {
    pub codec_type: u16,
    pub name: Option<String>,
    pub description: Option<String>,
    pub information_length: u16,
    pub information: Vec<u8>,
}

/// ASF Codec List Object (`asf_object_codec_list_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectCodecList {
    pub reserved: VlcGuid,
    pub codecs: Vec<AsfCodecEntry>,
}

/// ASF Marker entry (`asf_marker_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfMarker {
    pub offset: u64,
    pub presentation_time: u64,
    pub entry_length: u16,
    pub send_time: u32,
    pub flags: u32,
    pub marker_description_length: u32,
    pub marker_description: Option<String>,
}

/// ASF Marker Object (`asf_object_marker_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectMarker {
    pub reserved1: VlcGuid,
    pub count: u32,
    pub reserved2: u16,
    pub name: Option<String>,
    pub marker: Vec<AsfMarker>,
}

/// ASF Language List Object (`asf_object_language_list_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectLanguageList {
    pub language_count: u16,
    pub languages: Vec<Option<String>>,
}

/// Bitrate entry in `AsfObjectStreamBitrateProperties`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AsfStreamBitrateEntry {
    pub stream_number: u8,
    pub avg_bitrate: u32,
}

/// ASF Stream Bitrate Properties Object (`asf_object_stream_bitrate_properties_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectStreamBitrateProperties {
    pub bitrates: Vec<AsfStreamBitrateEntry>,
}

/// Timecode index entry (`asf_timecode_entry_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AsfTimecodeEntry {
    pub packet_number: u32,
    pub timecode: u32,
}

/// ASF Timecode Index Object (`asf_object_timecode_index_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectTimecodeIndex {
    pub index_entry_time_interval: u32,
    pub max_packet_count: u32,
    pub index_entry_count: u32,
    pub timecode_entry: Vec<AsfTimecodeEntry>,
}

/// ASF Timecode Index Parameters Object (`asf_object_timecode_index_parameters_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectTimecodeIndexParameters {
    pub index_entry_time_interval: u32,
    pub max_packet_count: u32,
    pub index_entry_count: u32,
}

/// Payload extension system descriptor (`asf_payload_extension_system_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfPayloadExtensionSystem {
    pub extension_id: VlcGuid,
    pub data_size: u16,
    pub info_length: u32,
    pub info: Vec<u8>,
}

/// Stream name entry inside `AsfObjectExtendedStreamProperties`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfStreamNameEntry {
    pub language_index: u16,
    pub name: Option<String>,
}

/// ASF Extended Stream Properties Object (`asf_object_extended_stream_properties_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectExtendedStreamProperties {
    pub start_time: u64,
    pub end_time: u64,
    pub data_bitrate: u32,
    pub buffer_size: u32,
    pub initial_buffer_fullness: u32,
    pub alternate_data_bitrate: u32,
    pub alternate_buffer_size: u32,
    pub alternate_initial_buffer_fullness: u32,
    pub maximum_object_size: u32,
    pub flags: u32,
    pub stream_number: u16,
    pub language_index: u16,
    pub average_time_per_frame: MsfTime,
    pub stream_names: Vec<AsfStreamNameEntry>,
    pub payload_extensions: Vec<AsfPayloadExtensionSystem>,
    pub has_embedded_stream_properties: bool,
}

/// ASF Advanced Mutual Exclusion Object (`asf_object_advanced_mutual_exclusion_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectAdvancedMutualExclusion {
    pub exclusion_type: AsfExclusionType,
    pub stream_numbers: Vec<u16>,
}

/// Prioritization entry in `AsfObjectStreamPrioritization`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AsfStreamPriorityEntry {
    pub stream_number: u16,
    pub priority_flag: u16,
}

/// ASF Stream Prioritization Object (`asf_object_stream_prioritization_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectStreamPrioritization {
    pub priorities: Vec<AsfStreamPriorityEntry>,
}

/// ASF Bitrate Mutual Exclusion Object (`asf_object_bitrate_mutual_exclusion_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectBitrateMutualExclusion {
    pub exclusion_type: AsfExclusionType,
    pub stream_numbers: Vec<u16>,
}

/// Single entry inside `AsfObjectExtendedContentDescription`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfExtendedContentEntry {
    pub name: Option<String>,
    pub value: Option<String>,
}

/// ASF Extended Content Description Object (`asf_object_extended_content_description_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfObjectExtendedContentDescription {
    pub entries: Vec<AsfExtendedContentEntry>,
}

/// Typed payload of an `AsfObject` (`union asf_object_u`).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum AsfObjectPayload {
    #[default]
    None,
    Header(AsfObjectHeader),
    Data(AsfObjectData),
    Index(AsfObjectIndex),
    FileProperties(AsfObjectFileProperties),
    StreamProperties(AsfObjectStreamProperties),
    HeaderExtension(AsfObjectHeaderExtension),
    Metadata(AsfObjectMetadata),
    CodecList(AsfObjectCodecList),
    Marker(AsfObjectMarker),
    ContentDescription(AsfObjectContentDescription),
    LanguageList(AsfObjectLanguageList),
    StreamBitrateProperties(AsfObjectStreamBitrateProperties),
    ExtendedStreamProperties(AsfObjectExtendedStreamProperties),
    AdvancedMutualExclusion(AsfObjectAdvancedMutualExclusion),
    StreamPrioritization(AsfObjectStreamPrioritization),
    BitrateMutualExclusion(AsfObjectBitrateMutualExclusion),
    ExtendedContentDescription(AsfObjectExtendedContentDescription),
    TimecodeIndex(AsfObjectTimecodeIndex),
    TimecodeIndexParameters(AsfObjectTimecodeIndexParameters),
    Raw,
}

/// Generic ASF object node (`asf_object_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsfObject {
    pub common: AsfObjectCommon,
    pub payload: AsfObjectPayload,
}

impl AsfObject {
    /// Count direct child objects matching `guid` (`ASF_CountObject`).
    pub fn count_object(&self, guid: &VlcGuid) -> usize {
        asf_count_object(&self.common, guid)
    }

    /// Find the `number`-th (0-indexed) direct child matching `guid` (`ASF_FindObject`).
    pub fn find_object(&self, guid: &VlcGuid, number: usize) -> Option<&AsfObject> {
        asf_find_object(&self.common, guid, number)
    }
}

/// Special root object returned by `asf_read_object_root` (`asf_object_root_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsfObjectRoot {
    pub common: AsfObjectCommon,
    hdr_idx: Option<usize>,
    data_idx: Option<usize>,
    index_idx: Option<usize>,
    timecode_index_idx: Option<usize>,
}

impl AsfObjectRoot {
    /// Top-level Header Object (`p_hdr`).
    pub fn header(&self) -> Option<&AsfObject> {
        self.hdr_idx.and_then(|i| self.common.children.get(i))
    }

    /// Top-level Data Object (`p_data`).
    pub fn data(&self) -> Option<&AsfObject> {
        self.data_idx.and_then(|i| self.common.children.get(i))
    }

    /// Top-level Simple Index Object (`p_index`).
    pub fn index(&self) -> Option<&AsfObject> {
        self.index_idx.and_then(|i| self.common.children.get(i))
    }

    /// Top-level Timecode Index Object (`p_timecode_index`).
    pub fn timecode_index(&self) -> Option<&AsfObject> {
        self.timecode_index_idx
            .and_then(|i| self.common.children.get(i))
    }

    /// File Properties Object inside Header (`p_fp`).
    pub fn file_properties(&self) -> Option<&AsfObjectFileProperties> {
        let hdr = self.header()?;
        let obj = hdr.find_object(&ASF_OBJECT_FILE_PROPERTIES_GUID, 0)?;
        match &obj.payload {
            AsfObjectPayload::FileProperties(fp) => Some(fp),
            _ => None,
        }
    }

    /// Header Extension Object inside Header (`p_he`).
    pub fn header_extension(&self) -> Option<&AsfObject> {
        let hdr = self.header()?;
        hdr.find_object(&ASF_OBJECT_HEADER_EXTENSION_GUID, 0)
    }

    /// Metadata Object inside Header Extension (`p_metadata`).
    pub fn metadata(&self) -> Option<&AsfObjectMetadata> {
        let he = self.header_extension()?;
        let obj = he.find_object(&ASF_OBJECT_METADATA_GUID, 0)?;
        match &obj.payload {
            AsfObjectPayload::Metadata(m) => Some(m),
            _ => None,
        }
    }

    /// Timecode Index Parameters Object inside Header Extension (`p_timecode_index_parameters`).
    pub fn timecode_index_parameters(&self) -> Option<&AsfObjectTimecodeIndexParameters> {
        let he = self.header_extension()?;
        let obj = he.find_object(&ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID, 0)?;
        match &obj.payload {
            AsfObjectPayload::TimecodeIndexParameters(p) => Some(p),
            _ => None,
        }
    }

    /// Count direct top-level children matching `guid` (`ASF_CountObject`).
    pub fn count_object(&self, guid: &VlcGuid) -> usize {
        asf_count_object(&self.common, guid)
    }

    /// Find the `number`-th direct top-level child matching `guid` (`ASF_FindObject`).
    pub fn find_object(&self, guid: &VlcGuid, number: usize) -> Option<&AsfObject> {
        asf_find_object(&self.common, guid, number)
    }

    /// Render the full object hierarchy debug tree (`ASF_ObjectDumpDebug`).
    pub fn dump_debug(&self) -> String {
        let mut out = String::new();
        asf_object_dump_debug(&self.common, 0, &mut out);
        out
    }
}

// ============================================================================
// Stream Trait & Adapters (replacing `stream_t *`)
// ============================================================================

/// Abstract random-access peekable stream matching VLC `stream_t` operations used by `libasf.c`.
pub trait AsfStream {
    /// Current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Seek to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Peek up to `len` bytes from the current position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Advance the stream by `len` bytes (`vlc_stream_Read(s, NULL, len)`).
    /// Returns the number of bytes actually skipped.
    fn read_skip(&mut self, len: usize) -> VlcResult<usize>;
}

/// Zero-copy `AsfStream` over an in-memory byte slice.
#[derive(Debug, Clone)]
pub struct AsfSliceStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> AsfSliceStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
}

impl<'a> AsfStream for AsfSliceStream<'a> {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let Ok(target) = usize::try_from(pos) else {
            return Err(VlcError::InvalidArg("seek position overflows usize".into()));
        };
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read_skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        self.pos += take;
        Ok(take)
    }
}

/// Buffered `AsfStream` adapter for any `std::io::Read + std::io::Seek`.
pub struct AsfBufferedStream<R> {
    inner: R,
    pos: u64,
    buf: Vec<u8>,
}

impl<R: Read + Seek> AsfBufferedStream<R> {
    pub fn new(mut inner: R) -> VlcResult<Self> {
        let pos = inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(Self {
            inner,
            pos,
            buf: Vec::new(),
        })
    }
}

impl<R: Read + Seek> AsfStream for AsfBufferedStream<R> {
    fn tell(&self) -> u64 {
        self.pos
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos >= self.pos {
            let delta = pos - self.pos;
            if let Ok(d) = usize::try_from(delta)
                && d <= self.buf.len()
            {
                self.buf.drain(..d);
                self.pos = pos;
                return Ok(());
            }
        }
        self.buf.clear();
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.pos = pos;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        while self.buf.len() < len {
            let need = len - self.buf.len();
            let chunk_cap = need.min(64 * 1024);
            let old_len = self.buf.len();
            self.buf.resize(old_len + chunk_cap, 0);
            match self.inner.read(&mut self.buf[old_len..]) {
                Ok(0) => {
                    self.buf.truncate(old_len);
                    break;
                }
                Ok(n) => {
                    self.buf.truncate(old_len + n);
                }
                Err(e) => {
                    self.buf.truncate(old_len);
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        let avail = self.buf.len().min(len);
        Ok(&self.buf[..avail])
    }

    fn read_skip(&mut self, len: usize) -> VlcResult<usize> {
        let in_buf = self.buf.len().min(len);
        self.buf.drain(..in_buf);
        self.pos += in_buf as u64;
        let mut skipped = in_buf;
        let rem = len - in_buf;
        if rem > 0 {
            let end = self
                .inner
                .seek(SeekFrom::End(0))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            let target = self.pos.saturating_add(rem as u64).min(end);
            let extra = (target - self.pos) as usize;
            self.inner
                .seek(SeekFrom::Start(target))
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.pos = target;
            skipped += extra;
        }
        Ok(skipped)
    }
}

// ============================================================================
// Bounds-Checked Binary Helpers (`ASF_HAVE`, `ASF_SKIP`, `ASF_READ*`)
// ============================================================================

/// Safe cursor over a peeked object buffer (`AsfObjectHelperHave/Skip/Read*`).
struct AsfCursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> AsfCursor<'a> {
    fn new(buf: &'a [u8], start: usize) -> Self {
        Self {
            buf,
            pos: start.min(buf.len()),
        }
    }

    fn pos(&self) -> usize {
        self.pos
    }

    /// `ASF_HAVE(n)`: check that `wanted` bytes remain readable.
    fn have(&self, wanted: usize) -> bool {
        self.buf.len().saturating_sub(self.pos) >= wanted
    }

    /// `ASF_SKIP(n)`: skip `wanted` bytes if possible, otherwise clamp to end.
    fn skip(&mut self, wanted: usize) {
        self.pos = self.pos.saturating_add(wanted).min(self.buf.len());
    }

    /// `ASF_READ1()`
    fn read_u8(&mut self) -> u8 {
        let ret = if self.have(1) {
            self.buf[self.pos]
        } else {
            0
        };
        self.skip(1);
        ret
    }

    /// `ASF_READ2()`
    fn read_u16(&mut self) -> u16 {
        let ret = if self.have(2) {
            u16::from_le_bytes([self.buf[self.pos], self.buf[self.pos + 1]])
        } else {
            0
        };
        self.skip(2);
        ret
    }

    /// `ASF_READ4()`
    fn read_u32(&mut self) -> u32 {
        let ret = if self.have(4) {
            u32::from_le_bytes([
                self.buf[self.pos],
                self.buf[self.pos + 1],
                self.buf[self.pos + 2],
                self.buf[self.pos + 3],
            ])
        } else {
            0
        };
        self.skip(4);
        ret
    }

    /// `ASF_READ8()`
    fn read_u64(&mut self) -> u64 {
        let ret = if self.have(8) {
            u64::from_le_bytes([
                self.buf[self.pos],
                self.buf[self.pos + 1],
                self.buf[self.pos + 2],
                self.buf[self.pos + 3],
                self.buf[self.pos + 4],
                self.buf[self.pos + 5],
                self.buf[self.pos + 6],
                self.buf[self.pos + 7],
            ])
        } else {
            0
        };
        self.skip(8);
        ret
    }

    fn read_guid(&mut self) -> Option<VlcGuid> {
        if !self.have(16) {
            self.skip(16);
            return None;
        }
        let g = VlcGuid::from_le_bytes(&self.buf[self.pos..self.pos + 16]);
        self.skip(16);
        g
    }

    fn read_bytes(&mut self, len: usize) -> Option<Vec<u8>> {
        if !self.have(len) {
            self.skip(len);
            return None;
        }
        let v = self.buf[self.pos..self.pos + len].to_vec();
        self.skip(len);
        Some(v)
    }

    /// `ASF_READS(n)`: read `size` bytes of UTF-16LE into a UTF-8 `String` if available.
    fn read_utf16le_string(&mut self, size: usize) -> Option<String> {
        let out = if self.have(size) {
            Some(decode_utf16le(&self.buf[self.pos..self.pos + size]))
        } else {
            None
        };
        self.skip(size);
        out
    }
}

/// Decode a UTF-16LE byte slice to UTF-8, stopping at the first NUL terminator
/// (matching VLC's `FromCharset("UTF-16LE", ...)` returning a NUL-terminated C string).
pub fn decode_utf16le(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0);
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

#[inline]
fn get_wle(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

#[inline]
fn get_dwle(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

#[inline]
fn get_qwle(buf: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        buf[off],
        buf[off + 1],
        buf[off + 2],
        buf[off + 3],
        buf[off + 4],
        buf[off + 5],
        buf[off + 6],
        buf[off + 7],
    ])
}

// ============================================================================
// Object Dispatch Table (`ASF_Object_Function[]`)
// ============================================================================

type ReadObjectFn = fn(&mut dyn AsfStream, &mut AsfObject) -> VlcResult<()>;

struct AsfObjectFunctionEntry {
    id: &'static VlcGuid,
    object_type: AsfObjectType,
    read_fn: Option<ReadObjectFn>,
}

static ASF_OBJECT_FUNCTIONS: &[AsfObjectFunctionEntry] = &[
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_HEADER_GUID,
        object_type: AsfObjectType::Header,
        read_fn: Some(asf_read_object_header),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_DATA_GUID,
        object_type: AsfObjectType::Data,
        read_fn: Some(asf_read_object_data),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_SIMPLE_INDEX_GUID,
        object_type: AsfObjectType::Index,
        read_fn: Some(asf_read_object_index),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_FILE_PROPERTIES_GUID,
        object_type: AsfObjectType::FileProperties,
        read_fn: Some(asf_read_object_file_properties),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_STREAM_PROPERTIES_GUID,
        object_type: AsfObjectType::StreamProperties,
        read_fn: Some(asf_read_object_stream_properties),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_HEADER_EXTENSION_GUID,
        object_type: AsfObjectType::HeaderExtension,
        read_fn: Some(asf_read_object_header_extension),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_METADATA_GUID,
        object_type: AsfObjectType::Metadata,
        read_fn: Some(asf_read_object_metadata),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_CODEC_LIST_GUID,
        object_type: AsfObjectType::CodecList,
        read_fn: Some(asf_read_object_codec_list),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_MARKER_GUID,
        object_type: AsfObjectType::Marker,
        read_fn: Some(asf_read_object_marker),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_PADDING,
        object_type: AsfObjectType::Padding,
        read_fn: None,
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_COMPATIBILITY_GUID,
        object_type: AsfObjectType::Other,
        read_fn: None,
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_CONTENT_DESCRIPTION_GUID,
        object_type: AsfObjectType::ContentDescription,
        read_fn: Some(asf_read_object_content_description),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_LANGUAGE_LIST,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_language_list),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_STREAM_BITRATE_PROPERTIES,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_stream_bitrate_properties),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_extended_stream_properties),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_ADVANCED_MUTUAL_EXCLUSION,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_advanced_mutual_exclusion),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_STREAM_PRIORITIZATION,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_stream_prioritization),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_BITRATE_MUTUAL_EXCLUSION_GUID,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_bitrate_mutual_exclusion),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_extended_content_description),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_TIMECODE_INDEX_GUID,
        object_type: AsfObjectType::TimecodeIndex,
        read_fn: Some(asf_read_object_timecode_index),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID,
        object_type: AsfObjectType::TimecodeIndexParameters,
        read_fn: Some(asf_read_object_timecode_index_parameters),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_CONTENT_ENCRYPTION_GUID,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_raw),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_ADVANCED_CONTENT_ENCRYPTION_GUID,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_raw),
    },
    AsfObjectFunctionEntry {
        id: &ASF_OBJECT_EXTENDED_CONTENT_ENCRYPTION_GUID,
        object_type: AsfObjectType::Other,
        read_fn: Some(asf_read_object_raw),
    },
];

fn asf_get_object_function(id: &VlcGuid) -> Option<&'static AsfObjectFunctionEntry> {
    ASF_OBJECT_FUNCTIONS
        .iter()
        .find(|entry| guidcmp(entry.id, id))
}

// ============================================================================
// Core Object Readers (`ASF_ReadObject*`)
// ============================================================================

fn asf_read_object_common(
    s: &mut dyn AsfStream,
    common: &mut AsfObjectCommon,
    level: u32,
) -> VlcResult<()> {
    let pos = s.tell();
    let peek = s.peek(ASF_OBJECT_COMMON_SIZE)?;
    if peek.len() < ASF_OBJECT_COMMON_SIZE {
        return Err(VlcError::Generic("short ASF object header".into()));
    }
    common.object_id = VlcGuid::from_le_bytes(&peek[..16])
        .ok_or_else(|| VlcError::Generic("invalid ASF object GUID".into()))?;
    common.object_size = get_qwle(peek, 16);
    common.object_pos = pos;
    common.level = level;
    Ok(())
}

fn asf_next_object(
    s: &mut dyn AsfStream,
    obj: Option<&AsfObjectCommon>,
    father_bounds: Option<(u64, u64)>,
    boundary: u64,
) -> VlcResult<()> {
    let pos = s.tell();
    if boundary != 0 && pos >= boundary {
        return Err(VlcError::Generic("reached ASF boundary".into()));
    }

    let tmp_common;
    let common = match obj {
        Some(c) => c,
        None => {
            let mut c = AsfObjectCommon::default();
            asf_read_object_common(s, &mut c, 0)?;
            tmp_common = c;
            &tmp_common
        }
    };

    if common.object_size == 0 {
        return Err(VlcError::Generic("zero-sized ASF object".into()));
    }

    let next_pos = common
        .object_pos
        .checked_add(common.object_size)
        .ok_or_else(|| VlcError::Generic("ASF object offset overflow".into()))?;

    if let Some((father_pos, father_size)) = father_bounds
        && father_size != 0
    {
        let father_end = father_pos.saturating_add(father_size);
        let min_next_end = next_pos.saturating_add(ASF_OBJECT_COMMON_SIZE as u64);
        if father_end < min_next_end {
            return Err(VlcError::Generic("next ASF object exceeds parent bounds".into()));
        }
    }

    s.seek(next_pos)
}

fn asf_read_object_header(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let peek = s.peek(30)?;
    if peek.len() < 30 {
        return Err(VlcError::Generic("short ASF header object".into()));
    }

    let hdr = AsfObjectHeader {
        sub_object_count: get_dwle(peek, ASF_OBJECT_COMMON_SIZE),
        reserved1: peek[28],
        reserved2: peek[29],
    };
    obj.payload = AsfObjectPayload::Header(hdr);

    if s.read_skip(30)? != 30 {
        return Err(VlcError::Generic("failed to advance past ASF header".into()));
    }

    let father_bounds = Some((obj.common.object_pos, obj.common.object_size));
    let child_depth = obj.common.level + 1;

    loop {
        let mut child = AsfObject::default();
        if asf_read_object_exp_depth(s, &mut child, child_depth).is_err() {
            break;
        }
        let child_common = child.common.clone();
        obj.common.children.push(child);
        if asf_next_object(s, Some(&child_common), father_bounds, 0).is_err() {
            break;
        }
    }

    Ok(())
}

fn asf_read_object_data(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let peek = s.peek(50)?;
    if peek.len() < 50 {
        return Err(VlcError::Generic("short ASF data object".into()));
    }
    let file_id = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid ASF data file_id".into()))?;
    let total_data_packets = get_qwle(peek, 40);
    let reserved = get_wle(peek, 48);
    obj.payload = AsfObjectPayload::Data(AsfObjectData {
        file_id,
        total_data_packets,
        reserved,
    });
    Ok(())
}

fn asf_read_object_index(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size < 56 || size > i32::MAX as u64 {
        return Ok(());
    }
    let size_usize = size as usize;
    let peek = s.peek(size_usize)?;
    if peek.len() < size_usize {
        return Ok(());
    }

    let file_id = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid ASF index file_id".into()))?;
    let index_entry_time_interval = get_qwle(peek, 40);
    let max_packet_count = get_dwle(peek, 48);
    let mut index_entry_count = get_dwle(peek, 52);

    if index_entry_time_interval == 0 {
        obj.payload = AsfObjectPayload::Index(AsfObjectIndex {
            file_id,
            index_entry_time_interval,
            max_packet_count,
            index_entry_count: 0,
            index_entry: Vec::new(),
        });
        return Err(VlcError::NoMem);
    }

    let max_possible = ((size_usize - 56) / 6) as u32;
    if index_entry_count > max_possible {
        index_entry_count = max_possible;
    }

    let mut entries = Vec::with_capacity(index_entry_count as usize);
    let mut off = 56;
    for _ in 0..index_entry_count {
        entries.push(AsfIndexEntry {
            packet_number: get_dwle(peek, off),
            packet_count: get_wle(peek, off + 4),
        });
        off += 6;
    }

    obj.payload = AsfObjectPayload::Index(AsfObjectIndex {
        file_id,
        index_entry_time_interval,
        max_packet_count,
        index_entry_count,
        index_entry: entries,
    });
    Ok(())
}

fn asf_read_object_file_properties(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let peek = s.peek(104)?;
    if peek.len() < 104 {
        return Err(VlcError::Generic("short ASF file properties object".into()));
    }

    let file_id = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid ASF file properties GUID".into()))?;
    let file_size = get_qwle(peek, 40);
    let creation_date = get_qwle(peek, 48);
    let data_packets_count = get_qwle(peek, 56);
    let play_duration = get_qwle(peek, 64);
    let send_duration = get_qwle(peek, 72);
    let preroll_ms = get_qwle(peek, 80);
    if preroll_ms > i32::MAX as u64 {
        return Err(VlcError::InvalidArg("ASF preroll exceeds INT32_MAX".into()));
    }
    let preroll = vlc_tick_from_ms(preroll_ms as i64);
    let flags = get_dwle(peek, 88);
    let min_data_packet_size = get_dwle(peek, 92).max(1);
    let max_data_packet_size = get_dwle(peek, 96).max(1);
    let max_bitrate = get_dwle(peek, 100);

    obj.payload = AsfObjectPayload::FileProperties(AsfObjectFileProperties {
        file_id,
        file_size,
        creation_date,
        data_packets_count,
        play_duration,
        send_duration,
        preroll,
        flags,
        min_data_packet_size,
        max_data_packet_size,
        max_bitrate,
    });
    Ok(())
}

fn asf_read_object_metadata(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size < 26 || size > i32::MAX as u64 {
        return Err(VlcError::Generic("invalid ASF metadata object size".into()));
    }
    let size_usize = size as usize;
    let peek = s.peek(size_usize)?;
    if peek.len() < size_usize {
        return Err(VlcError::Generic("short ASF metadata object".into()));
    }

    let declared_count = get_wle(peek, ASF_OBJECT_COMMON_SIZE) as u32;
    let mut cur = AsfCursor::new(peek, 26);
    let mut records = Vec::with_capacity((declared_count as usize).min(4096));

    for _ in 0..declared_count {
        if !cur.have(2 + 2 + 2 + 2 + 4) {
            break;
        }
        if cur.read_u16() != 0 {
            break;
        }
        let stream = cur.read_u16();
        let i_name = cur.read_u16();
        let record_type = cur.read_u16();
        let i_data = cur.read_u32();

        if u32::MAX - (i_name as u32) < i_data || !cur.have((i_name as usize) + (i_data as usize)) {
            break;
        }

        let name = cur.read_utf16le_string(i_name as usize);
        let mut rec = AsfMetadataRecord {
            stream,
            record_type,
            name,
            val: 0,
            data_len: 0,
            data: Vec::new(),
            string_val: None,
        };

        match record_type {
            ASF_METADATA_TYPE_STRING => {
                rec.string_val = cur.read_utf16le_string(i_data as usize);
                if rec.string_val.is_some() {
                    rec.data_len = (i_data / 2) as u16;
                }
            }
            ASF_METADATA_TYPE_BYTE => {
                if let Some(bytes) = cur.read_bytes(i_data as usize) {
                    rec.data_len = i_data as u16;
                    rec.data = bytes;
                }
            }
            ASF_METADATA_TYPE_QWORD => {
                rec.val = cur.read_u64();
            }
            ASF_METADATA_TYPE_DWORD => {
                rec.val = cur.read_u32() as u64;
            }
            ASF_METADATA_TYPE_WORD | ASF_METADATA_TYPE_BOOL => {
                rec.val = cur.read_u16() as u64;
            }
            _ => {
                cur.skip(i_data as usize);
            }
        }
        records.push(rec);
    }

    let record_entries_count = records.len() as u32;
    obj.payload = AsfObjectPayload::Metadata(AsfObjectMetadata {
        record_entries_count,
        record: records,
    });
    Ok(())
}

fn asf_read_object_header_extension(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF header extension too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 46 {
        return Err(VlcError::Generic("short ASF header extension".into()));
    }

    let reserved1 = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid ASF header extension GUID".into()))?;
    let reserved2 = get_wle(peek, 40);
    let header_extension_size = get_dwle(peek, 42);

    let header_extension_data = if header_extension_size != 0 {
        if peek.len() - 46 < header_extension_size as usize {
            return Err(VlcError::Generic(
                "truncated ASF header extension payload".into(),
            ));
        }
        peek[46..46 + header_extension_size as usize].to_vec()
    } else {
        Vec::new()
    };

    obj.payload = AsfObjectPayload::HeaderExtension(AsfObjectHeaderExtension {
        reserved1,
        reserved2,
        header_extension_size,
        header_extension_data,
    });

    if header_extension_size == 0 {
        return Ok(());
    }

    if s.read_skip(46)? != 46 {
        return Err(VlcError::Generic(
            "failed to advance past ASF header extension header".into(),
        ));
    }

    let father_bounds = Some((obj.common.object_pos, obj.common.object_size));
    let child_depth = obj.common.level + 1;

    loop {
        let mut child = AsfObject::default();
        if asf_read_object_exp_depth(s, &mut child, child_depth).is_err() {
            break;
        }
        let child_common = child.common.clone();
        obj.common.children.push(child);
        if asf_next_object(s, Some(&child_common), father_bounds, 0).is_err() {
            break;
        }
    }

    Ok(())
}

fn asf_read_object_stream_properties(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF stream properties too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 78 {
        return Err(VlcError::Generic("short ASF stream properties object".into()));
    }

    let stream_type = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid stream_type GUID".into()))?;
    let error_correction_type = VlcGuid::from_le_bytes(&peek[40..56])
        .ok_or_else(|| VlcError::Generic("invalid error_correction_type GUID".into()))?;
    let time_offset = get_qwle(peek, 56);
    let type_specific_data_length = get_dwle(peek, 64);
    let error_correction_data_length = get_dwle(peek, 68);
    let flags = get_wle(peek, 72);
    let stream_number = (flags & 0x07f) as u8;
    if stream_number as usize > ASF_MAX_STREAMNUMBER {
        return Err(VlcError::Generic("invalid ASF stream number".into()));
    }
    let reserved = get_dwle(peek, 74);

    let mut rem = peek.len() - 78;
    let type_len = type_specific_data_length as usize;
    let err_len = error_correction_data_length as usize;

    let type_specific_data = if type_len > 0 {
        if rem < type_len {
            return Err(VlcError::Generic(
                "truncated ASF stream type-specific data".into(),
            ));
        }
        rem -= type_len;
        peek[78..78 + type_len].to_vec()
    } else {
        Vec::new()
    };

    let error_correction_data = if err_len > 0 {
        if rem < err_len {
            return Err(VlcError::Generic(
                "truncated ASF stream error-correction data".into(),
            ));
        }
        peek[78 + type_len..78 + type_len + err_len].to_vec()
    } else {
        Vec::new()
    };

    obj.payload = AsfObjectPayload::StreamProperties(AsfObjectStreamProperties {
        stream_type,
        error_correction_type,
        time_offset,
        type_specific_data_length,
        error_correction_data_length,
        flags,
        stream_number,
        reserved,
        type_specific_data,
        error_correction_data,
    });
    Ok(())
}

fn asf_read_object_codec_list(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF codec list too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 44 {
        return Err(VlcError::Generic("short ASF codec list object".into()));
    }

    let reserved = VlcGuid::from_le_bytes(&peek[ASF_OBJECT_COMMON_SIZE..40])
        .ok_or_else(|| VlcError::Generic("invalid codec list reserved GUID".into()))?;
    let count = get_dwle(peek, 40);

    let mut cur = AsfCursor::new(peek, 44);
    let mut codecs = Vec::with_capacity((count as usize).min(256));

    for _ in 0..count {
        if !cur.have(6) {
            return Err(VlcError::Generic("truncated ASF codec entry".into()));
        }
        let codec_type = cur.read_u16();
        let name_chars = cur.read_u16() as usize;
        let name = cur.read_utf16le_string(2 * name_chars);
        let desc_chars = cur.read_u16() as usize;
        let description = cur.read_utf16le_string(2 * desc_chars);
        let information_length = cur.read_u16();
        let information = cur
            .read_bytes(information_length as usize)
            .unwrap_or_default();

        codecs.push(AsfCodecEntry {
            codec_type,
            name,
            description,
            information_length,
            information,
        });
    }

    obj.payload = AsfObjectPayload::CodecList(AsfObjectCodecList { reserved, codecs });
    Ok(())
}

fn asf_read_object_content_description(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF content description too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 34 {
        return Err(VlcError::Generic("short ASF content description".into()));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    let i_title = cur.read_u16() as usize;
    let i_artist = cur.read_u16() as usize;
    let i_copyright = cur.read_u16() as usize;
    let i_description = cur.read_u16() as usize;
    let i_rating = cur.read_u16() as usize;

    if !cur.have(i_title + i_artist + i_copyright + i_description + i_rating) {
        return Err(VlcError::Generic(
            "truncated ASF content description strings".into(),
        ));
    }

    let title = cur.read_utf16le_string(i_title);
    let artist = cur.read_utf16le_string(i_artist);
    let copyright = cur.read_utf16le_string(i_copyright);
    let description = cur.read_utf16le_string(i_description);
    let rating = cur.read_utf16le_string(i_rating);

    obj.payload = AsfObjectPayload::ContentDescription(AsfObjectContentDescription {
        title,
        artist,
        copyright,
        description,
        rating,
    });
    Ok(())
}

fn asf_read_object_language_list(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF language list too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 26 {
        return Err(VlcError::Generic("short ASF language list".into()));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    let declared = cur.read_u16();
    let mut languages = Vec::with_capacity((declared as usize).min(256));
    for _ in 0..declared {
        if !cur.have(1) {
            break;
        }
        let len = cur.read_u8() as usize;
        languages.push(cur.read_utf16le_string(len));
    }

    let language_count = languages.len() as u16;
    obj.payload = AsfObjectPayload::LanguageList(AsfObjectLanguageList {
        language_count,
        languages,
    });
    Ok(())
}

fn asf_read_object_stream_bitrate_properties(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF stream bitrate properties too large".into(),
        ));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 26 {
        return Err(VlcError::Generic(
            "short ASF stream bitrate properties".into(),
        ));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    let count = (cur.read_u16() as usize).min(ASF_MAX_STREAMNUMBER);
    let mut bitrates = Vec::with_capacity(count);
    for _ in 0..count {
        if !cur.have(2 + 4) {
            break;
        }
        let stream_number = (cur.read_u16() & 0x7f) as u8;
        if stream_number as usize > ASF_MAX_STREAMNUMBER {
            return Err(VlcError::Generic("invalid stream number in bitrate".into()));
        }
        let avg_bitrate = cur.read_u32();
        bitrates.push(AsfStreamBitrateEntry {
            stream_number,
            avg_bitrate,
        });
    }

    obj.payload =
        AsfObjectPayload::StreamBitrateProperties(AsfObjectStreamBitrateProperties { bitrates });
    Ok(())
}

fn asf_read_object_extended_stream_properties(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF extended stream properties too large".into(),
        ));
    }
    let peek_len = s.peek(size as usize)?.len();
    if peek_len < 88 {
        return Err(VlcError::Generic(
            "short ASF extended stream properties".into(),
        ));
    }

    // Parse into owned locals so `s` is no longer borrowed when reading tail sub-objects.
    let (mut esp, cursor_pos) = {
        let peek = s.peek(size as usize)?;
        let base = &peek[ASF_OBJECT_COMMON_SIZE..];

        let start_time = get_qwle(base, 0);
        let end_time = get_qwle(base, 8);
        let data_bitrate = get_dwle(base, 16);
        let buffer_size = get_dwle(base, 20);
        let initial_buffer_fullness = get_dwle(base, ASF_OBJECT_COMMON_SIZE);
        let alternate_data_bitrate = get_dwle(base, 28);
        let alternate_buffer_size = get_dwle(base, 32);
        let alternate_initial_buffer_fullness = get_dwle(base, 36);
        let maximum_object_size = get_dwle(base, 40);
        let flags = get_dwle(base, 44);
        let stream_number = get_wle(base, 48);
        if stream_number as usize > ASF_MAX_STREAMNUMBER {
            return Err(VlcError::Generic(
                "invalid stream number in extended stream properties".into(),
            ));
        }
        let language_index = get_wle(base, 50);
        let average_time_per_frame = get_qwle(base, 52);
        let stream_name_count = get_wle(base, 60);
        let payload_extension_system_count = get_wle(base, 62);

        let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE + 64);

        let mut stream_names = Vec::with_capacity((stream_name_count as usize).min(256));
        for _ in 0..stream_name_count {
            if !cur.have(2 + 2) {
                break;
            }
            let lang = cur.read_u16();
            let len = cur.read_u16() as usize;
            let name = cur.read_utf16le_string(len);
            stream_names.push(AsfStreamNameEntry {
                language_index: lang,
                name,
            });
        }

        let mut payload_extensions =
            Vec::with_capacity((payload_extension_system_count as usize).min(256));
        for _ in 0..payload_extension_system_count {
            if !cur.have(16 + 2 + 4) {
                break;
            }
            let Some(extension_id) = cur.read_guid() else {
                break;
            };
            let data_size = cur.read_u16();
            let info_length = cur.read_u32();
            let info = if info_length != 0 {
                if !cur.have(info_length as usize) {
                    break;
                }
                cur.read_bytes(info_length as usize).unwrap_or_default()
            } else {
                Vec::new()
            };
            payload_extensions.push(AsfPayloadExtensionSystem {
                extension_id,
                data_size,
                info_length,
                info,
            });
        }

        let esp = AsfObjectExtendedStreamProperties {
            start_time,
            end_time,
            data_bitrate,
            buffer_size,
            initial_buffer_fullness,
            alternate_data_bitrate,
            alternate_buffer_size,
            alternate_initial_buffer_fullness,
            maximum_object_size,
            flags,
            stream_number,
            language_index,
            average_time_per_frame,
            stream_names,
            payload_extensions,
            has_embedded_stream_properties: false,
        };
        (esp, cur.pos())
    };

    if cursor_pos < peek_len {
        if s.read_skip(cursor_pos)? != cursor_pos {
            return Err(VlcError::Generic(
                "failed to advance to extended stream properties tail object".into(),
            ));
        }
        let mut child = AsfObject::default();
        if asf_read_object_exp_depth(s, &mut child, obj.common.level + 1).is_ok() {
            esp.has_embedded_stream_properties = true;
            obj.common.children.push(child);
        }
    }

    obj.payload = AsfObjectPayload::ExtendedStreamProperties(esp);
    Ok(())
}

fn parse_exclusion_type(guid: &VlcGuid) -> AsfExclusionType {
    if guidcmp(guid, &ASF_GUID_MUTEX_LANGUAGE) {
        AsfExclusionType::Language
    } else if guidcmp(guid, &ASF_GUID_MUTEX_BITRATE) {
        AsfExclusionType::Bitrate
    } else {
        AsfExclusionType::Unknown
    }
}

fn asf_read_object_advanced_mutual_exclusion(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF advanced mutual exclusion too large".into(),
        ));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 42 {
        return Err(VlcError::Generic(
            "short ASF advanced mutual exclusion".into(),
        ));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    if !cur.have(16 + 2 + 2) {
        return Err(VlcError::Generic(
            "truncated ASF advanced mutual exclusion".into(),
        ));
    }
    let guid = cur
        .read_guid()
        .ok_or_else(|| VlcError::Generic("missing mutex GUID".into()))?;
    let exclusion_type = parse_exclusion_type(&guid);
    let count = cur.read_u16();

    let mut stream_numbers = Vec::with_capacity((count as usize).min(ASF_MAX_STREAMNUMBER + 1));
    for _ in 0..count {
        if !cur.have(2) {
            break;
        }
        let num = cur.read_u16();
        if num as usize > ASF_MAX_STREAMNUMBER {
            break;
        }
        stream_numbers.push(num);
    }

    obj.payload = AsfObjectPayload::AdvancedMutualExclusion(AsfObjectAdvancedMutualExclusion {
        exclusion_type,
        stream_numbers,
    });
    Ok(())
}

fn asf_read_object_stream_prioritization(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF stream prioritization too large".into(),
        ));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 26 {
        return Err(VlcError::Generic("short ASF stream prioritization".into()));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    let count = cur.read_u16();
    let mut priorities = Vec::with_capacity((count as usize).min(256));
    for _ in 0..count {
        if !cur.have(2 + 2) {
            break;
        }
        let stream_number = cur.read_u16();
        let priority_flag = cur.read_u16();
        priorities.push(AsfStreamPriorityEntry {
            stream_number,
            priority_flag,
        });
    }

    obj.payload =
        AsfObjectPayload::StreamPrioritization(AsfObjectStreamPrioritization { priorities });
    Ok(())
}

fn asf_read_object_bitrate_mutual_exclusion(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF bitrate mutual exclusion too large".into(),
        ));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 42 {
        return Err(VlcError::Generic(
            "short ASF bitrate mutual exclusion".into(),
        ));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    if !cur.have(16 + 2 + 2) {
        return Err(VlcError::Generic(
            "truncated ASF bitrate mutual exclusion".into(),
        ));
    }
    let guid = cur
        .read_guid()
        .ok_or_else(|| VlcError::Generic("missing mutex GUID".into()))?;
    let exclusion_type = parse_exclusion_type(&guid);
    let count = cur.read_u16();

    let mut stream_numbers = Vec::with_capacity((count as usize).min(ASF_MAX_STREAMNUMBER + 1));
    for _ in 0..count {
        if !cur.have(2) {
            break;
        }
        let num = cur.read_u16();
        if num as usize > ASF_MAX_STREAMNUMBER {
            return Err(VlcError::Generic(
                "invalid stream number in bitrate mutual exclusion".into(),
            ));
        }
        stream_numbers.push(num);
    }

    obj.payload = AsfObjectPayload::BitrateMutualExclusion(AsfObjectBitrateMutualExclusion {
        exclusion_type,
        stream_numbers,
    });
    Ok(())
}

fn asf_read_object_extended_content_description(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";

    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic(
            "ASF extended content description too large".into(),
        ));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < 26 {
        return Err(VlcError::Generic(
            "short ASF extended content description".into(),
        ));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    let count = cur.read_u16();
    let mut entries = Vec::with_capacity((count as usize).min(4096));

    for _ in 0..count {
        if !cur.have(2 + 2 + 2) {
            break;
        }
        let name_len = cur.read_u16() as usize;
        let name = cur.read_utf16le_string(name_len);
        let value_type = cur.read_u16();
        let value_len = cur.read_u16();

        let value = match value_type {
            ASF_METADATA_TYPE_STRING => cur.read_utf16le_string(value_len as usize),
            ASF_METADATA_TYPE_BYTE => {
                let mut hex_str = String::with_capacity(2 * value_len as usize);
                for _ in 0..value_len {
                    let v = cur.read_u8();
                    hex_str.push(HEX[(v >> 4) as usize] as char);
                    hex_str.push(HEX[(v & 0x0f) as usize] as char);
                }
                Some(hex_str)
            }
            ASF_METADATA_TYPE_BOOL => {
                let b = cur.read_u8() != 0;
                if value_len > 0 {
                    cur.skip((value_len - 1) as usize);
                }
                Some(if b { "true" } else { "false" }.to_string())
            }
            ASF_METADATA_TYPE_DWORD => Some(cur.read_u32().to_string()),
            ASF_METADATA_TYPE_QWORD => Some(cur.read_u64().to_string()),
            ASF_METADATA_TYPE_WORD => Some(cur.read_u16().to_string()),
            _ => {
                cur.skip(value_len as usize);
                None
            }
        };

        entries.push(AsfExtendedContentEntry { name, value });
    }

    obj.payload =
        AsfObjectPayload::ExtendedContentDescription(AsfObjectExtendedContentDescription {
            entries,
        });
    Ok(())
}

fn asf_read_object_marker(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size > i32::MAX as u64 {
        return Err(VlcError::Generic("ASF marker object too large".into()));
    }
    let peek = s.peek(size as usize)?;
    if peek.len() < ASF_OBJECT_COMMON_SIZE {
        return Err(VlcError::Generic("short ASF marker object".into()));
    }

    let mut cur = AsfCursor::new(peek, ASF_OBJECT_COMMON_SIZE);
    if !cur.have(16 + 4 + 2 + 2) {
        return Err(VlcError::Generic("truncated ASF marker header".into()));
    }

    let reserved1 = cur
        .read_guid()
        .ok_or_else(|| VlcError::Generic("invalid marker GUID".into()))?;
    let count = cur.read_u32();
    let reserved2 = cur.read_u16();
    let name_len = cur.read_u16() as usize;
    let name = cur.read_utf16le_string(name_len);

    let mut markers = Vec::with_capacity((count as usize).min(4096));
    for _ in 0..count {
        if !cur.have(8 + 8 + 2 + 4 + 4 + 4) {
            break;
        }
        let offset = cur.read_u64();
        let presentation_time = cur.read_u64();
        let entry_length = cur.read_u16();
        let send_time = cur.read_u32();
        let flags = cur.read_u32();
        let mut desc_len = cur.read_u32();
        let marker_description = if desc_len <= u32::MAX / 2 {
            cur.read_utf16le_string((desc_len * 2) as usize)
        } else {
            desc_len = 0;
            None
        };
        markers.push(AsfMarker {
            offset,
            presentation_time,
            entry_length,
            send_time,
            flags,
            marker_description_length: desc_len,
            marker_description,
        });
    }

    obj.payload = AsfObjectPayload::Marker(AsfObjectMarker {
        reserved1,
        count,
        reserved2,
        name,
        marker: markers,
    });
    Ok(())
}

fn asf_read_object_timecode_index(s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size < 48 || size > i32::MAX as u64 {
        return Ok(());
    }
    let size_usize = size as usize;
    let peek = s.peek(size_usize)?;
    if peek.len() < size_usize {
        return Ok(());
    }

    let index_entry_time_interval = get_dwle(peek, 28);
    let max_packet_count = get_dwle(peek, 32);
    let index_entry_count = ((size_usize - 48) / 8) as u32;

    let mut entries = Vec::with_capacity(index_entry_count as usize);
    let mut off = 48;
    for _ in 0..index_entry_count {
        entries.push(AsfTimecodeEntry {
            timecode: get_dwle(peek, off),
            packet_number: get_dwle(peek, off + 4),
        });
        off += 8;
    }

    obj.payload = AsfObjectPayload::TimecodeIndex(AsfObjectTimecodeIndex {
        index_entry_time_interval,
        max_packet_count,
        index_entry_count,
        timecode_entry: entries,
    });
    Ok(())
}

fn asf_read_object_timecode_index_parameters(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
) -> VlcResult<()> {
    let size = obj.common.object_size;
    if size < 40 || size > i32::MAX as u64 {
        return Ok(());
    }
    let size_usize = size as usize;
    let peek = s.peek(size_usize)?;
    if peek.len() < size_usize {
        return Ok(());
    }

    let index_entry_time_interval = get_dwle(peek, ASF_OBJECT_COMMON_SIZE);
    let max_packet_count = get_dwle(peek, ASF_OBJECT_COMMON_SIZE + 8);
    let index_entry_count = get_dwle(peek, ASF_OBJECT_COMMON_SIZE + 12);

    obj.payload = AsfObjectPayload::TimecodeIndexParameters(AsfObjectTimecodeIndexParameters {
        index_entry_time_interval,
        max_packet_count,
        index_entry_count,
    });
    Ok(())
}

fn asf_read_object_raw(_s: &mut dyn AsfStream, obj: &mut AsfObject) -> VlcResult<()> {
    obj.payload = AsfObjectPayload::Raw;
    Ok(())
}

fn asf_read_object_exp_depth(
    s: &mut dyn AsfStream,
    obj: &mut AsfObject,
    depth: u32,
) -> VlcResult<()> {
    if depth as usize >= ASF_MAX_DEPTH {
        return Err(VlcError::Generic("ASF object depth limit exceeded".into()));
    }

    *obj = AsfObject::default();
    asf_read_object_common(s, &mut obj.common, depth)?;

    if obj.common.object_size < ASF_OBJECT_COMMON_SIZE as u64 {
        return Err(VlcError::Generic(
            "corrupted ASF object (size < 24)".into(),
        ));
    }

    if let Some(reader) = asf_get_object_function(&obj.common.object_id) {
        obj.common.object_type = reader.object_type;
        if let Some(read_fn) = reader.read_fn {
            read_fn(s, obj)?;
        }
    }

    Ok(())
}

// ============================================================================
// Debug Dump (`ASF_ObjectDumpDebug`)
// ============================================================================

static ASF_OBJECT_DUMP_DEBUG_INFO: &[(&VlcGuid, &str)] = &[
    (&VLC_OBJECT_ROOT_GUID, "Root"),
    (&ASF_OBJECT_HEADER_GUID, "Header"),
    (&ASF_OBJECT_DATA_GUID, "Data"),
    (&ASF_OBJECT_INDEX_GUID, "Index"),
    (&ASF_OBJECT_SIMPLE_INDEX_GUID, "Simple Index"),
    (&ASF_OBJECT_FILE_PROPERTIES_GUID, "File Properties"),
    (&ASF_OBJECT_STREAM_PROPERTIES_GUID, "Stream Properties"),
    (&ASF_OBJECT_CONTENT_DESCRIPTION_GUID, "Content Description"),
    (&ASF_OBJECT_HEADER_EXTENSION_GUID, "Header Extension"),
    (&ASF_OBJECT_METADATA_GUID, "Metadata"),
    (&ASF_OBJECT_CODEC_LIST_GUID, "Codec List"),
    (&ASF_OBJECT_MARKER_GUID, "Marker"),
    (&ASF_OBJECT_STREAM_TYPE_AUDIO, "Stream Type Audio"),
    (&ASF_OBJECT_STREAM_TYPE_VIDEO, "Stream Type Video"),
    (&ASF_OBJECT_STREAM_TYPE_COMMAND, "Stream Type Command"),
    (&ASF_OBJECT_LANGUAGE_LIST, "Language List"),
    (
        &ASF_OBJECT_STREAM_BITRATE_PROPERTIES,
        "Stream Bitrate Properties",
    ),
    (&ASF_OBJECT_PADDING, "Padding"),
    (
        &ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID,
        "Extended Stream Properties",
    ),
    (
        &ASF_OBJECT_ADVANCED_MUTUAL_EXCLUSION,
        "Advanced Mutual Exclusion",
    ),
    (&ASF_OBJECT_STREAM_PRIORITIZATION, "Stream Prioritization"),
    (
        &ASF_OBJECT_BITRATE_MUTUAL_EXCLUSION_GUID,
        "Bitrate Mutual Exclusion",
    ),
    (
        &ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION,
        "Extended content description",
    ),
    (&ASF_OBJECT_TIMECODE_INDEX_GUID, "Timecode Index"),
    (
        &ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID,
        "Timecode Index Parameters",
    ),
    (&ASF_OBJECT_CONTENT_ENCRYPTION_GUID, "Content Encryption"),
    (
        &ASF_OBJECT_ADVANCED_CONTENT_ENCRYPTION_GUID,
        "Advanced Content Encryption",
    ),
    (
        &ASF_OBJECT_EXTENDED_CONTENT_ENCRYPTION_GUID,
        "Extended Content Encryption",
    ),
    (&NONASF_OBJECT_INDEX_PLACEHOLDER_GUID, "Index Placeholder"),
    (&NONASF_OBJECT_COMPATIBILITY, "Object Compatibility"),
];

/// Look up the human-readable debug name for an ASF GUID.
pub fn asf_object_debug_name(id: &VlcGuid) -> &'static str {
    ASF_OBJECT_DUMP_DEBUG_INFO
        .iter()
        .find(|(guid, _)| guidcmp(guid, id))
        .map(|(_, name)| *name)
        .unwrap_or("Unknown")
}

fn asf_object_dump_debug(node: &AsfObjectCommon, level: usize, out: &mut String) {
    if level >= 100 {
        return;
    }
    for _ in 0..level {
        out.push_str("|   ");
    }
    let name = asf_object_debug_name(&node.object_id);
    out.push_str(&format!(
        "+ '{}' GUID {} size:{} pos:{}\n",
        name, node.object_id, node.object_size, node.object_pos
    ));
    for child in &node.children {
        asf_object_dump_debug(&child.common, level + 1, out);
    }
}

// ============================================================================
// Public Entry Points (`ASF_ReadObjectRoot`, `ASF_CountObject`, `ASF_FindObject`)
// ============================================================================

/// Parse the top-level ASF object hierarchy from `s` (`ASF_ReadObjectRoot`).
pub fn asf_read_object_root(s: &mut dyn AsfStream, seekable: bool) -> Option<AsfObjectRoot> {
    let mut root = AsfObjectRoot {
        common: AsfObjectCommon {
            object_type: AsfObjectType::Root,
            level: 0,
            object_id: VLC_OBJECT_ROOT_GUID,
            object_size: 0,
            object_pos: s.tell(),
            children: Vec::new(),
        },
        hdr_idx: None,
        data_idx: None,
        index_idx: None,
        timecode_index_idx: None,
    };

    let mut boundary: u64 = 0;

    loop {
        let mut obj = AsfObject::default();
        if asf_read_object_exp_depth(s, &mut obj, 1).is_err() {
            break;
        }
        let idx = root.common.children.len();
        let obj_type = obj.common.object_type;
        let obj_size = obj.common.object_size;
        let obj_id = obj.common.object_id;

        match obj_type {
            AsfObjectType::Header => {
                if root.index_idx.is_none() && root.data_idx.is_none() && root.hdr_idx.is_none() {
                    root.hdr_idx = Some(idx);
                }
            }
            AsfObjectType::Data => {
                if root.index_idx.is_none() && root.data_idx.is_none() {
                    root.data_idx = Some(idx);
                }
            }
            AsfObjectType::Index => {
                if root.index_idx.is_none() {
                    root.index_idx = Some(idx);
                }
            }
            AsfObjectType::TimecodeIndex => {
                if root.timecode_index_idx.is_none() {
                    root.timecode_index_idx = Some(idx);
                }
            }
            _ => {}
        }

        if guidcmp(&obj_id, &ASF_OBJECT_FILE_PROPERTIES_GUID)
            && let AsfObjectPayload::FileProperties(ref fp) = obj.payload
        {
            boundary = fp.file_size;
        }

        let obj_common = obj.common.clone();
        root.common.children.push(obj);

        if obj_type == AsfObjectType::Data && obj_size <= 50 {
            // Probably a dump of broadcasted ASF.
            break;
        }
        if !seekable && root.hdr_idx.is_some() && root.data_idx.is_some() {
            // For unseekable stream it's enough to play.
            break;
        }
        if asf_next_object(s, Some(&obj_common), None, boundary).is_err() {
            break;
        }
    }

    if root.header().is_some()
        && root.data().is_some()
        && root.file_properties().is_some()
    {
        return Some(root);
    }

    None
}

/// Count direct child objects whose GUID equals `guid` (`ASF_CountObject`).
pub fn asf_count_object(parent: &AsfObjectCommon, guid: &VlcGuid) -> usize {
    parent
        .children
        .iter()
        .filter(|child| guidcmp(&child.common.object_id, guid))
        .count()
}

/// Find the `number`-th (0-based) direct child object whose GUID equals `guid` (`ASF_FindObject`).
pub fn asf_find_object<'a>(
    parent: &'a AsfObjectCommon,
    guid: &VlcGuid,
    number: usize,
) -> Option<&'a AsfObject> {
    parent
        .children
        .iter()
        .filter(|child| guidcmp(&child.common.object_id, guid))
        .nth(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_object(buf: &mut Vec<u8>, guid: VlcGuid, body: &[u8]) {
        let total = (ASF_OBJECT_COMMON_SIZE + body.len()) as u64;
        buf.extend_from_slice(&guid.to_le_bytes());
        buf.extend_from_slice(&total.to_le_bytes());
        buf.extend_from_slice(body);
    }

    fn encode_utf16le_nul(s: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity((s.len() + 1) * 2);
        for u in s.encode_utf16() {
            out.extend_from_slice(&u.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn guid_roundtrip_and_utf16le_decode() {
        let raw = ASF_OBJECT_HEADER_GUID.to_le_bytes();
        let parsed = VlcGuid::from_le_bytes(&raw).expect("valid 16-byte GUID");
        assert_eq!(parsed, ASF_OBJECT_HEADER_GUID);
        assert!(guidcmp(&parsed, &ASF_OBJECT_HEADER_GUID));

        let utf16 = encode_utf16le_nul("MediaStrike ASF");
        assert_eq!(decode_utf16le(&utf16), "MediaStrike ASF");
        assert_eq!(decode_utf16le(&[0x41, 0x00, 0x42]), "A");
    }

    #[test]
    fn parse_minimal_asf_root_with_header_and_data() {
        // File Properties body (104 - 24 = 80 bytes)
        let mut fp_body = Vec::new();
        let file_id = VlcGuid::new(0x1122_3344, 0x5566, 0x7788, [1, 2, 3, 4, 5, 6, 7, 8]);
        fp_body.extend_from_slice(&file_id.to_le_bytes());
        fp_body.extend_from_slice(&512u64.to_le_bytes()); // file_size
        fp_body.extend_from_slice(&0u64.to_le_bytes()); // creation_date
        fp_body.extend_from_slice(&10u64.to_le_bytes()); // data_packets_count
        fp_body.extend_from_slice(&20_000_000u64.to_le_bytes()); // play_duration
        fp_body.extend_from_slice(&19_000_000u64.to_le_bytes()); // send_duration
        fp_body.extend_from_slice(&3000u64.to_le_bytes()); // preroll_ms
        fp_body.extend_from_slice(&ASF_FILE_PROPERTIES_SEEKABLE.to_le_bytes());
        fp_body.extend_from_slice(&1024u32.to_le_bytes()); // min_data_packet_size
        fp_body.extend_from_slice(&2048u32.to_le_bytes()); // max_data_packet_size
        fp_body.extend_from_slice(&128_000u32.to_le_bytes()); // max_bitrate

        // Content Description body
        let title = encode_utf16le_nul("Test Track");
        let artist = encode_utf16le_nul("Tester");
        let mut cd_body = Vec::new();
        cd_body.extend_from_slice(&(title.len() as u16).to_le_bytes());
        cd_body.extend_from_slice(&(artist.len() as u16).to_le_bytes());
        cd_body.extend_from_slice(&0u16.to_le_bytes());
        cd_body.extend_from_slice(&0u16.to_le_bytes());
        cd_body.extend_from_slice(&0u16.to_le_bytes());
        cd_body.extend_from_slice(&title);
        cd_body.extend_from_slice(&artist);

        // Build Header children
        let mut hdr_body = Vec::new();
        hdr_body.extend_from_slice(&2u32.to_le_bytes()); // sub_object_count
        hdr_body.push(0x01);
        hdr_body.push(0x02);
        push_object(&mut hdr_body, ASF_OBJECT_FILE_PROPERTIES_GUID, &fp_body);
        push_object(&mut hdr_body, ASF_OBJECT_CONTENT_DESCRIPTION_GUID, &cd_body);

        // Build Data object body (50 - 24 = 26 bytes, <= 50 total)
        let mut data_body = Vec::new();
        data_body.extend_from_slice(&file_id.to_le_bytes());
        data_body.extend_from_slice(&10u64.to_le_bytes());
        data_body.extend_from_slice(&0u16.to_le_bytes());

        let mut asf = Vec::new();
        push_object(&mut asf, ASF_OBJECT_HEADER_GUID, &hdr_body);
        push_object(&mut asf, ASF_OBJECT_DATA_GUID, &data_body);

        let mut stream = AsfSliceStream::new(&asf);
        let root = asf_read_object_root(&mut stream, true).expect("valid ASF root");

        let fp = root.file_properties().expect("file properties present");
        assert_eq!(fp.file_id, file_id);
        assert_eq!(fp.preroll, vlc_tick_from_ms(3000));
        assert_eq!(fp.min_data_packet_size, 1024);
        assert_eq!(fp.max_bitrate, 128_000);

        let hdr = root.header().expect("header present");
        assert_eq!(hdr.count_object(&ASF_OBJECT_FILE_PROPERTIES_GUID), 1);
        let cd = hdr
            .find_object(&ASF_OBJECT_CONTENT_DESCRIPTION_GUID, 0)
            .expect("content description");
        match &cd.payload {
            AsfObjectPayload::ContentDescription(d) => {
                assert_eq!(d.title.as_deref(), Some("Test Track"));
                assert_eq!(d.artist.as_deref(), Some("Tester"));
            }
            other => panic!("unexpected payload: {other:?}"),
        }

        let dump = root.dump_debug();
        assert!(dump.contains("+ 'Root'"));
        assert!(dump.contains("|   + 'Header'"));
        assert!(dump.contains("|   |   + 'File Properties'"));
    }

    #[test]
    fn extended_content_description_and_simple_index() {
        // Extended Content Description with String, Bool, DWord, Byte entries
        let mut ec_body = Vec::new();
        ec_body.extend_from_slice(&4u16.to_le_bytes());

        let k1 = encode_utf16le_nul("WM/AlbumTitle");
        let v1 = encode_utf16le_nul("Demo");
        ec_body.extend_from_slice(&(k1.len() as u16).to_le_bytes());
        ec_body.extend_from_slice(&k1);
        ec_body.extend_from_slice(&ASF_METADATA_TYPE_STRING.to_le_bytes());
        ec_body.extend_from_slice(&(v1.len() as u16).to_le_bytes());
        ec_body.extend_from_slice(&v1);

        let k2 = encode_utf16le_nul("IsVBR");
        ec_body.extend_from_slice(&(k2.len() as u16).to_le_bytes());
        ec_body.extend_from_slice(&k2);
        ec_body.extend_from_slice(&ASF_METADATA_TYPE_BOOL.to_le_bytes());
        ec_body.extend_from_slice(&4u16.to_le_bytes());
        ec_body.extend_from_slice(&1u32.to_le_bytes());

        let k3 = encode_utf16le_nul("WM/TrackNumber");
        ec_body.extend_from_slice(&(k3.len() as u16).to_le_bytes());
        ec_body.extend_from_slice(&k3);
        ec_body.extend_from_slice(&ASF_METADATA_TYPE_DWORD.to_le_bytes());
        ec_body.extend_from_slice(&4u16.to_le_bytes());
        ec_body.extend_from_slice(&7u32.to_le_bytes());

        let k4 = encode_utf16le_nul("TagBytes");
        ec_body.extend_from_slice(&(k4.len() as u16).to_le_bytes());
        ec_body.extend_from_slice(&k4);
        ec_body.extend_from_slice(&ASF_METADATA_TYPE_BYTE.to_le_bytes());
        ec_body.extend_from_slice(&2u16.to_le_bytes());
        ec_body.extend_from_slice(&[0xAB, 0x0F]);

        let mut ec_buf = Vec::new();
        push_object(&mut ec_buf, ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION, &ec_body);
        let mut s = AsfSliceStream::new(&ec_buf);
        let mut obj = AsfObject::default();
        asf_read_object_exp_depth(&mut s, &mut obj, 1).expect("read ext content desc");
        match obj.payload {
            AsfObjectPayload::ExtendedContentDescription(ec) => {
                assert_eq!(ec.entries.len(), 4);
                assert_eq!(ec.entries[0].value.as_deref(), Some("Demo"));
                assert_eq!(ec.entries[1].value.as_deref(), Some("true"));
                assert_eq!(ec.entries[2].value.as_deref(), Some("7"));
                assert_eq!(ec.entries[3].value.as_deref(), Some("AB0F"));
            }
            other => panic!("unexpected payload: {other:?}"),
        }

        // Simple Index with clamped entry count
        let mut idx_body = Vec::new();
        idx_body.extend_from_slice(&ASF_OBJECT_NULL_GUID.to_le_bytes());
        idx_body.extend_from_slice(&10_000_000u64.to_le_bytes());
        idx_body.extend_from_slice(&3u32.to_le_bytes());
        idx_body.extend_from_slice(&999u32.to_le_bytes()); // intentionally oversized count
        idx_body.extend_from_slice(&42u32.to_le_bytes());
        idx_body.extend_from_slice(&2u16.to_le_bytes());

        let mut idx_buf = Vec::new();
        push_object(&mut idx_buf, ASF_OBJECT_SIMPLE_INDEX_GUID, &idx_body);
        let mut s2 = AsfSliceStream::new(&idx_buf);
        let mut obj2 = AsfObject::default();
        asf_read_object_exp_depth(&mut s2, &mut obj2, 0).expect("read simple index");
        match obj2.payload {
            AsfObjectPayload::Index(idx) => {
                assert_eq!(idx.index_entry_count, 1);
                assert_eq!(idx.index_entry[0].packet_number, 42);
                assert_eq!(idx.index_entry[0].packet_count, 2);
            }
            other => panic!("unexpected payload: {other:?}"),
        }
    }

    #[test]
    fn reject_corrupt_and_oversized_preroll() {
        let mut bad = Vec::new();
        bad.extend_from_slice(&ASF_OBJECT_HEADER_GUID.to_le_bytes());
        bad.extend_from_slice(&12u64.to_le_bytes()); // < 24
        let mut s = AsfSliceStream::new(&bad);
        assert!(asf_read_object_root(&mut s, true).is_none());

        // File properties with preroll > INT32_MAX must fail
        let mut fp_body = vec![0u8; 80];
        let bad_preroll = (i32::MAX as u64) + 1;
        fp_body[56..64].copy_from_slice(&bad_preroll.to_le_bytes());
        let mut fp_buf = Vec::new();
        push_object(&mut fp_buf, ASF_OBJECT_FILE_PROPERTIES_GUID, &fp_body);
        let mut s2 = AsfSliceStream::new(&fp_buf);
        let mut obj = AsfObject::default();
        assert!(asf_read_object_exp_depth(&mut s2, &mut obj, 1).is_err());
    }
}
