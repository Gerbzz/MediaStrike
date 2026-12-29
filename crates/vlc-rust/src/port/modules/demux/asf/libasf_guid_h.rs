//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/libasf_guid.h`.
//!
//! Copyright (C) 2001-2004, 2011 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// ASF object type identifiers (`ASF_OBJECT_*` enum from `libasf_guid.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

pub const ASF_OBJECT_NULL: u32 = AsfObjectType::Null as u32;
pub const ASF_OBJECT_ROOT: u32 = AsfObjectType::Root as u32;
pub const ASF_OBJECT_HEADER: u32 = AsfObjectType::Header as u32;
pub const ASF_OBJECT_DATA: u32 = AsfObjectType::Data as u32;
pub const ASF_OBJECT_INDEX: u32 = AsfObjectType::Index as u32;
pub const ASF_OBJECT_FILE_PROPERTIES: u32 = AsfObjectType::FileProperties as u32;
pub const ASF_OBJECT_STREAM_PROPERTIES: u32 = AsfObjectType::StreamProperties as u32;
pub const ASF_OBJECT_HEADER_EXTENSION: u32 = AsfObjectType::HeaderExtension as u32;
pub const ASF_OBJECT_CODEC_LIST: u32 = AsfObjectType::CodecList as u32;
pub const ASF_OBJECT_MARKER: u32 = AsfObjectType::Marker as u32;
pub const ASF_OBJECT_CONTENT_DESCRIPTION: u32 = AsfObjectType::ContentDescription as u32;
pub const ASF_OBJECT_METADATA: u32 = AsfObjectType::Metadata as u32;
pub const ASF_OBJECT_PADDING: u32 = AsfObjectType::Padding as u32;
pub const ASF_OBJECT_TIMECODE_INDEX: u32 = AsfObjectType::TimecodeIndex as u32;
pub const ASF_OBJECT_TIMECODE_INDEX_PARAMETERS: u32 =
    AsfObjectType::TimecodeIndexParameters as u32;
pub const ASF_OBJECT_OTHER: u32 = AsfObjectType::Other as u32;

/// 128-bit Microsoft / ASF GUID (`vlc_guid_t` / `GUID` from `vlc_codecs.h`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl VlcGuid {
    /// Construct a GUID from its four standard Microsoft/ASF fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parse a GUID from a 16-byte little-endian ASF wire buffer.
    pub const fn from_le_bytes(bytes: [u8; 16]) -> Self {
        let data1 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let data2 = u16::from_le_bytes([bytes[4], bytes[5]]);
        let data3 = u16::from_le_bytes([bytes[6], bytes[7]]);
        let data4 = [
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ];
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Serialize a GUID into a 16-byte little-endian ASF wire buffer.
    pub const fn to_le_bytes(self) -> [u8; 16] {
        let d1 = self.data1.to_le_bytes();
        let d2 = self.data2.to_le_bytes();
        let d3 = self.data3.to_le_bytes();
        [
            d1[0], d1[1], d1[2], d1[3], d2[0], d2[1], d3[0], d3[1], self.data4[0], self.data4[1],
            self.data4[2], self.data4[3], self.data4[4], self.data4[5], self.data4[6],
            self.data4[7],
        ]
    }

    /// Returns `true` if all 16 bytes are zero (`ASF_OBJECT_NULL_GUID`).
    pub const fn is_null(self) -> bool {
        self.data1 == 0
            && self.data2 == 0
            && self.data3 == 0
            && self.data4[0] == 0
            && self.data4[1] == 0
            && self.data4[2] == 0
            && self.data4[3] == 0
            && self.data4[4] == 0
            && self.data4[5] == 0
            && self.data4[6] == 0
            && self.data4[7] == 0
    }
}

impl fmt::Debug for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VlcGuid({self})")
    }
}

impl fmt::Display for VlcGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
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

pub const ASF_OBJECT_NULL_GUID: VlcGuid =
    VlcGuid::new(0x0000_0000, 0x0000, 0x0000, [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

pub const VLC_OBJECT_ROOT_GUID: VlcGuid =
    VlcGuid::new(0x0000_0000, 0x0000, 0x0000, [0x56, 0x4C, 0x43, 0x52, 0x4F, 0x4F, 0x54, 0x00]);

/* Top-Level object */
pub const ASF_OBJECT_HEADER_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);

pub const ASF_OBJECT_DATA_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2636, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);

pub const ASF_OBJECT_SIMPLE_INDEX_GUID: VlcGuid =
    VlcGuid::new(0x3300_0890, 0xE5B1, 0x11CF, [0x89, 0xF4, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xCB]);

pub const ASF_OBJECT_INDEX_GUID: VlcGuid =
    VlcGuid::new(0xD6E2_29D3, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

/* Header object */
pub const ASF_OBJECT_FILE_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x8cab_dca1, 0xa947, 0x11cf, [0x8e, 0xe4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

pub const ASF_OBJECT_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0xB7DC_0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

pub const ASF_OBJECT_HEADER_EXTENSION_GUID: VlcGuid =
    VlcGuid::new(0x5FBF_03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

pub const ASF_OBJECT_CODEC_LIST_GUID: VlcGuid =
    VlcGuid::new(0x86D1_5240, 0x311D, 0x11D0, [0xA3, 0xA4, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);

pub const ASF_OBJECT_MARKER_GUID: VlcGuid =
    VlcGuid::new(0xF487_CD01, 0xA951, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

pub const ASF_OBJECT_CONTENT_DESCRIPTION_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2633, 0x668E, 0x11CF, [0xa6, 0xd9, 0x00, 0xaa, 0x00, 0x62, 0xce, 0x6c]);

pub const ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION: VlcGuid =
    VlcGuid::new(0xD2D0_A440, 0xE307, 0x11D2, [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50]);

pub const ASF_OBJECT_PADDING_GUID: VlcGuid =
    VlcGuid::new(0x1806_D474, 0xCADF, 0x4509, [0xA4, 0xBA, 0x9A, 0xAB, 0xCB, 0x96, 0xAA, 0xE8]);

/* Header Extension object */
pub const ASF_OBJECT_ADVANCED_MUTUAL_EXCLUSION: VlcGuid =
    VlcGuid::new(0xA086_49CF, 0x4775, 0x4670, [0x8A, 0x16, 0x6E, 0x35, 0x35, 0x75, 0x66, 0xCD]);

pub const ASF_OBJECT_STREAM_PRIORITIZATION: VlcGuid =
    VlcGuid::new(0xD4FE_D15B, 0x88D3, 0x454F, [0x81, 0xF0, 0xED, 0x5C, 0x45, 0x99, 0x9E, 0x24]);

pub const ASF_OBJECT_METADATA_GUID: VlcGuid =
    VlcGuid::new(0xC5F8_CBEA, 0x5BAF, 0x4877, [0x84, 0x67, 0xAA, 0x8C, 0x44, 0xFA, 0x4C, 0xCA]);

/* Stream Properties object */
pub const ASF_OBJECT_STREAM_TYPE_AUDIO: VlcGuid =
    VlcGuid::new(0xF869_9E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

pub const ASF_OBJECT_STREAM_TYPE_VIDEO: VlcGuid =
    VlcGuid::new(0xbc19_efc0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

pub const ASF_OBJECT_STREAM_TYPE_COMMAND: VlcGuid =
    VlcGuid::new(0x59DA_CFC0, 0x59E6, 0x11D0, [0xA3, 0xAC, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);

pub const ASF_OBJECT_STREAM_TYPE_BINARY: VlcGuid =
    VlcGuid::new(0x3AFB_65E2, 0x47EF, 0x40F2, [0xAC, 0x2C, 0x70, 0xA9, 0x0D, 0x71, 0xD3, 0x43]);

/* Top-level (extended) */
pub const ASF_OBJECT_MEDIA_INDEX_GUID: VlcGuid =
    VlcGuid::new(0xFEB1_03F8, 0x12AD, 0x4C64, [0x84, 0x0F, 0x2A, 0x1D, 0x2F, 0x7A, 0xD4, 0x8C]);

pub const ASF_OBJECT_TIMECODE_INDEX_GUID: VlcGuid =
    VlcGuid::new(0x3CB7_3FD0, 0x0C4A, 0x4803, [0x95, 0x3D, 0xED, 0xF7, 0xB6, 0x22, 0x8F, 0x0C]);

/* Header (extended) */
pub const ASF_OBJECT_SCRIPT_COMMAND_GUID: VlcGuid =
    VlcGuid::new(0x1EFB_1A30, 0x0B62, 0x11D0, [0xA3, 0x9B, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);

pub const ASF_OBJECT_BITRATE_MUTUAL_EXCLUSION_GUID: VlcGuid =
    VlcGuid::new(0xD6E2_29DC, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

pub const ASF_OBJECT_ERROR_CORRECTION_GUID: VlcGuid =
    VlcGuid::new(0x75B2_2635, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);

pub const ASF_OBJECT_CONTENT_BRANDING_GUID: VlcGuid =
    VlcGuid::new(0x2211_B3FA, 0xBD23, 0x11D2, [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E]);

pub const ASF_OBJECT_STREAM_BITRATE_PROPERTIES: VlcGuid =
    VlcGuid::new(0x7BF8_75CE, 0x468D, 0x11D1, [0x8D, 0x82, 0x00, 0x60, 0x97, 0xC9, 0xA2, 0xB2]);

pub const ASF_OBJECT_CONTENT_ENCRYPTION_GUID: VlcGuid =
    VlcGuid::new(0x2211_B3FB, 0xBD23, 0x11D2, [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E]);

pub const ASF_OBJECT_EXTENDED_CONTENT_ENCRYPTION_GUID: VlcGuid =
    VlcGuid::new(0x298A_E614, 0x2622, 0x4C17, [0xB9, 0x35, 0xDA, 0xE0, 0x7E, 0xE9, 0x28, 0x9C]);

pub const ASF_OBJECT_DIGITAL_SIGNATURE_GUID: VlcGuid =
    VlcGuid::new(0x2211_B3FC, 0xBD23, 0x11D2, [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E]);

/* Header extension (extended) */
pub const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: VlcGuid =
    VlcGuid::new(0x14E6_A5CB, 0xC672, 0x4332, [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A]);

pub const ASF_OBJECT_GROUP_MUTUAL_EXCLUSION_GUID: VlcGuid =
    VlcGuid::new(0xD146_5A40, 0x5A79, 0x4338, [0xB7, 0x1B, 0xE3, 0x6B, 0x8F, 0xD6, 0xC2, 0x49]);

pub const ASF_OBJECT_BANDWIDTH_SHARING_GUID: VlcGuid =
    VlcGuid::new(0xA696_09E6, 0x517B, 0x11D2, [0xB6, 0xAF, 0x00, 0xC0, 0x4F, 0xD9, 0x08, 0xE9]);

pub const ASF_OBJECT_LANGUAGE_LIST: VlcGuid =
    VlcGuid::new(0x7C43_46A9, 0xEFE0, 0x4BFC, [0xB2, 0x29, 0x39, 0x3E, 0xDE, 0x41, 0x5C, 0x85]);

pub const ASF_OBJECT_METADATA_LIBRARY_GUID: VlcGuid =
    VlcGuid::new(0x4423_1C94, 0x9498, 0x49D1, [0xA1, 0x41, 0x1D, 0x13, 0x4E, 0x45, 0x70, 0x54]);

pub const ASF_OBJECT_INDEX_PARAMETERS_GUID: VlcGuid =
    VlcGuid::new(0xD6E2_29DF, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

pub const ASF_OBJECT_MEDIA_OBJECT_INDEX_PARAMETERS_GUID: VlcGuid =
    VlcGuid::new(0x6B20_3BAD, 0x3F11, 0x48E4, [0xAC, 0xA8, 0xD7, 0x61, 0x3D, 0xE2, 0xCF, 0xA7]);

pub const ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID: VlcGuid =
    VlcGuid::new(0xF55E_496D, 0x9797, 0x4B5D, [0x8C, 0x8B, 0x60, 0x4D, 0xFE, 0x9B, 0xFB, 0x24]);

pub const ASF_OBJECT_COMPATIBILITY_GUID: VlcGuid =
    VlcGuid::new(0x26F1_8B5D, 0x4584, 0x47EC, [0x9F, 0x5F, 0x0E, 0x65, 0x1F, 0x04, 0x52, 0xC9]);

pub const ASF_OBJECT_ADVANCED_CONTENT_ENCRYPTION_GUID: VlcGuid =
    VlcGuid::new(0x4305_8533, 0x6981, 0x49E6, [0x9B, 0x74, 0xAD, 0x12, 0xCB, 0x86, 0xD5, 0x8C]);

/* Extended stream types & reserved GUIDs */
pub const ASF_OBJECT_EXTENDED_STREAM_TYPE_AUDIO: VlcGuid =
    VlcGuid::new(0x3117_8C9D, 0x03E1, 0x4528, [0xB5, 0x82, 0x3D, 0xF9, 0xDB, 0x22, 0xF5, 0x03]);

pub const ASF_GUID_RESERVED_1: VlcGuid =
    VlcGuid::new(0xABD3_D211, 0xA9BA, 0x11cf, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);

pub const ASF_GUID_RESERVED_2: VlcGuid =
    VlcGuid::new(0x86D1_5241, 0x311D, 0x11D0, [0xA3, 0xA4, 0x00, 0xA0, 0xC9, 0x03, 0x48, 0xF6]);

/* Stream Properties Object Error Correction */
pub const ASF_NO_ERROR_CORRECTION_GUID: VlcGuid =
    VlcGuid::new(0x20FB_5700, 0x5B55, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);

pub const ASF_GUID_AUDIO_CONCEAL_SPREAD: VlcGuid =
    VlcGuid::new(0xBFC3_CD50, 0x618F, 0x11CF, [0x8B, 0xB2, 0x00, 0xAA, 0x00, 0xB4, 0xE2, 0x20]);

/* Mutual exclusion */
pub const ASF_GUID_MUTEX_LANGUAGE: VlcGuid =
    VlcGuid::new(0xD6E2_2A00, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

pub const ASF_GUID_MUTEX_BITRATE: VlcGuid =
    VlcGuid::new(0xD6E2_2A01, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

pub const ASF_GUID_MUTEX_UNKNOWN: VlcGuid =
    VlcGuid::new(0xD6E2_2A02, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);

/* Obscure GUIDs */
pub const NONASF_OBJECT_INDEX_PLACEHOLDER_GUID: VlcGuid =
    VlcGuid::new(0xD9AA_DE20, 0x7C17, 0x4F9C, [0xBC, 0x28, 0x85, 0x55, 0xDD, 0x98, 0xE2, 0xA2]);

pub const NONASF_OBJECT_COMPATIBILITY: VlcGuid =
    VlcGuid::new(0x26F1_8B5D, 0x4584, 0x47EC, [0x9F, 0x5F, 0x0E, 0x65, 0x1F, 0x04, 0x52, 0xC9]);

/* Media Foundation Payload Extensions for non-compressed payloads */
pub const MFASF_SAMPLEEXTENSION_SAMPLEDURATION_GUID: VlcGuid =
    VlcGuid::new(0xC6BD_9450, 0x867F, 0x4907, [0x83, 0xA3, 0xC7, 0x79, 0x21, 0xB7, 0x33, 0xAD]);

pub const MFASF_SAMPLEEXTENSION_OUTPUTCLEANPOINT_GUID: VlcGuid =
    VlcGuid::new(0xF72A_3C6F, 0x6EB4, 0x4EBC, [0xB1, 0x92, 0x09, 0xAD, 0x97, 0x59, 0xE8, 0x28]);

pub const MFASF_SAMPLEEXTENSION_SMTPE_GUID: VlcGuid =
    VlcGuid::new(0x3995_95EC, 0x8667, 0x4E2D, [0x8F, 0xDB, 0x98, 0x81, 0x4C, 0xE7, 0x6C, 0x1E]);

pub const MFASF_SAMPLEEXTENSION_FILENAME_GUID: VlcGuid =
    VlcGuid::new(0xE165_EC0E, 0x19ED, 0x45D7, [0xB4, 0xA7, 0x25, 0xCB, 0xD1, 0xE2, 0x8E, 0x9B]);

pub const MFASF_SAMPLEEXTENSION_CONTENTTYPE_GUID: VlcGuid =
    VlcGuid::new(0xD590_DC20, 0x07BC, 0x436C, [0x9C, 0xF7, 0xF3, 0xBB, 0xFB, 0xF1, 0xA4, 0xDC]);

pub const MFASF_SAMPLEEXTENSION_PIXELASPECTRATIO_GUID: VlcGuid =
    VlcGuid::new(0x1B1E_E554, 0xF9EA, 0x4BC8, [0x82, 0x1A, 0x37, 0x6B, 0x74, 0xE4, 0xC4, 0xB8]);

pub const MFASF_SAMPLEEXTENSION_ENCRYPTIONSAMPLEID_GUID: VlcGuid =
    VlcGuid::new(0x6698_B84E, 0x0AFA, 0x4330, [0xAE, 0xB2, 0x1C, 0x0A, 0x98, 0xD7, 0xA4, 0x4D]);

pub const MFASF_SAMPLEEXTENSION_ENCRYPTIONKEYID_GUID: VlcGuid =
    VlcGuid::new(0x7637_6591, 0x795F, 0x4DA1, [0x86, 0xED, 0x9D, 0x46, 0xEC, 0xA1, 0x09, 0x49]);

/* DVR sample extensions */
pub const ASF_DVR_SAMPLEEXTENSION_VIDEOFRAME_GUID: VlcGuid =
    VlcGuid::new(0xDD64_32CC, 0xE229, 0x40DB, [0x80, 0xF6, 0xD2, 0x63, 0x28, 0xD2, 0x76, 0x1F]);

pub const ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID: VlcGuid =
    VlcGuid::new(0xFD3C_C02A, 0x06DB, 0x4CFA, [0x80, 0x1C, 0x72, 0x12, 0xd3, 0x87, 0x45, 0xE4]);

/// Port of `ASF_GetGUID(vlc_guid_t *p_guid, const uint8_t *p_data)`.
///
/// Reads a 16-byte little-endian ASF GUID from `data`.
pub fn asf_get_guid(data: &[u8]) -> VlcResult<VlcGuid> {
    let bytes: [u8; 16] = data
        .get(..16)
        .ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "ASF GUID requires at least 16 bytes, got {}",
                data.len()
            ))
        })?
        .try_into()
        .map_err(|_| VlcError::InvalidArg("failed to slice 16-byte ASF GUID".to_string()))?;
    Ok(VlcGuid::from_le_bytes(bytes))
}

/// Out-parameter variant matching `ASF_GetGUID(vlc_guid_t *p_guid, const uint8_t *p_data)`.
pub fn asf_get_guid_into(guid: &mut VlcGuid, data: &[u8]) -> VlcResult<()> {
    *guid = asf_get_guid(data)?;
    Ok(())
}

/// Classify a `VlcGuid` into its corresponding [`AsfObjectType`].
pub const fn asf_object_type_from_guid(guid: &VlcGuid) -> AsfObjectType {
    let b = guid.to_le_bytes();
    if bytes_eq(&b, &ASF_OBJECT_NULL_GUID.to_le_bytes()) {
        AsfObjectType::Null
    } else if bytes_eq(&b, &VLC_OBJECT_ROOT_GUID.to_le_bytes()) {
        AsfObjectType::Root
    } else if bytes_eq(&b, &ASF_OBJECT_HEADER_GUID.to_le_bytes()) {
        AsfObjectType::Header
    } else if bytes_eq(&b, &ASF_OBJECT_DATA_GUID.to_le_bytes()) {
        AsfObjectType::Data
    } else if bytes_eq(&b, &ASF_OBJECT_INDEX_GUID.to_le_bytes())
        || bytes_eq(&b, &ASF_OBJECT_SIMPLE_INDEX_GUID.to_le_bytes())
    {
        AsfObjectType::Index
    } else if bytes_eq(&b, &ASF_OBJECT_FILE_PROPERTIES_GUID.to_le_bytes()) {
        AsfObjectType::FileProperties
    } else if bytes_eq(&b, &ASF_OBJECT_STREAM_PROPERTIES_GUID.to_le_bytes()) {
        AsfObjectType::StreamProperties
    } else if bytes_eq(&b, &ASF_OBJECT_HEADER_EXTENSION_GUID.to_le_bytes()) {
        AsfObjectType::HeaderExtension
    } else if bytes_eq(&b, &ASF_OBJECT_CODEC_LIST_GUID.to_le_bytes()) {
        AsfObjectType::CodecList
    } else if bytes_eq(&b, &ASF_OBJECT_MARKER_GUID.to_le_bytes()) {
        AsfObjectType::Marker
    } else if bytes_eq(&b, &ASF_OBJECT_CONTENT_DESCRIPTION_GUID.to_le_bytes()) {
        AsfObjectType::ContentDescription
    } else if bytes_eq(&b, &ASF_OBJECT_METADATA_GUID.to_le_bytes()) {
        AsfObjectType::Metadata
    } else if bytes_eq(&b, &ASF_OBJECT_PADDING_GUID.to_le_bytes()) {
        AsfObjectType::Padding
    } else if bytes_eq(&b, &ASF_OBJECT_TIMECODE_INDEX_GUID.to_le_bytes()) {
        AsfObjectType::TimecodeIndex
    } else if bytes_eq(&b, &ASF_OBJECT_TIMECODE_INDEX_PARAMETERS_GUID.to_le_bytes()) {
        AsfObjectType::TimecodeIndexParameters
    } else {
        AsfObjectType::Other
    }
}

const fn bytes_eq(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut i = 0;
    while i < 16 {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asf_get_guid_roundtrip_header() {
        // ASF Header Object GUID wire bytes (little-endian Data1, Data2, Data3 + big-endian Data4)
        let wire: [u8; 16] = [
            0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62,
            0xCE, 0x6C,
        ];
        let parsed = asf_get_guid(&wire).expect("16-byte GUID should parse");
        assert_eq!(parsed, ASF_OBJECT_HEADER_GUID);
        assert_eq!(parsed.to_le_bytes(), wire);
        assert_eq!(
            parsed.to_string(),
            "75B22630-668E-11CF-A6D9-00AA0062CE6C"
        );
    }

    #[test]
    fn test_asf_get_guid_short_buffer_error() {
        let short = [0u8; 15];
        let err = asf_get_guid(&short).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let mut out = ASF_OBJECT_HEADER_GUID;
        assert!(asf_get_guid_into(&mut out, &short).is_err());
        assert_eq!(out, ASF_OBJECT_HEADER_GUID);
    }

    #[test]
    fn test_root_and_null_guids_and_object_classification() {
        assert!(ASF_OBJECT_NULL_GUID.is_null());
        assert!(!VLC_OBJECT_ROOT_GUID.is_null());
        assert_eq!(&VLC_OBJECT_ROOT_GUID.data4, b"VLCROOT\0");

        assert_eq!(
            asf_object_type_from_guid(&ASF_OBJECT_NULL_GUID),
            AsfObjectType::Null
        );
        assert_eq!(
            asf_object_type_from_guid(&VLC_OBJECT_ROOT_GUID),
            AsfObjectType::Root
        );
        assert_eq!(
            asf_object_type_from_guid(&ASF_OBJECT_DATA_GUID),
            AsfObjectType::Data
        );
        assert_eq!(
            asf_object_type_from_guid(&ASF_OBJECT_STREAM_TYPE_VIDEO),
            AsfObjectType::Other
        );
    }

    #[test]
    fn test_enum_discriminants_and_shared_compat_guid() {
        assert_eq!(ASF_OBJECT_NULL, 0);
        assert_eq!(ASF_OBJECT_OTHER, 15);
        assert_eq!(ASF_OBJECT_COMPATIBILITY_GUID, NONASF_OBJECT_COMPATIBILITY);
        assert_ne!(
            ASF_OBJECT_STREAM_TYPE_AUDIO,
            ASF_OBJECT_STREAM_TYPE_VIDEO
        );
    }
}
