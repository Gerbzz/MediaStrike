//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_strings.h`
//! (descriptions for ISO/IEC 13818-1 and ARIB B-10 MPEG-TS known values).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_strings.h`
//! - Copyright (C) 2015-2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Fallback descriptions for reserved and user-private ISO/IEC 13818-1 values
/// (`ISO13818_1_other_descs`).
pub const ISO13818_1_OTHER_DESCS: [&str; 2] = [
    "ISO/IEC 13818-1 Reserved",
    "User Private",
];

/// ISO/IEC 13818-1 elementary stream type descriptions indexed by stream_type
/// (`0x00..=0x2F`, `ISO13818_1_streamstypes_descs`).
pub const ISO13818_1_STREAMSTYPES_DESCS: [&str; 48] = [
    "ISO/IEC Reserved",
    "ISO/IEC 11172 Video",
    "ISO/IEC 13818-2 Video or ISO/IEC 11172-2 constrained parameter video stream",
    "ISO/IEC 11172 Audio",
    "ISO/IEC 13818-3 Audio",
    "ISO/IEC 13818-1 private_sections",
    "ISO/IEC 13818-1 PES packets containing private data",
    "ISO/IEC 13522 MHEG",
    "ISO/IEC 13818-1 Annex A DSM CC",
    // ^ 0x08
    "ITU-T Rec. H.222.1",
    "ISO/IEC 13818-6 type A",
    "ISO/IEC 13818-6 type B",
    "ISO/IEC 13818-6 type C",
    "ISO/IEC 13818-6 type D",
    "ISO/IEC 13818-1 auxiliary",
    "ISO/IEC 13818-7 Audio with ADTS transport",
    // ^ 0x0F
    "ISO/IEC 14496-2 Visual",
    "ISO/IEC 14496-3 Audio with LATM transport",
    "ISO/IEC 14496-1 SL-packetized or FlexMux stream carried in PES packets",
    "ISO/IEC 14496-1 SL-packetized or FlexMux stream carried in sections",
    "ISO/IEC 13818-6 Synchronized download protocol",
    "Metadata carried in PES packets",
    "Metadata carried in metadata_sections",
    "Metadata carried in ISO/IEC 13818-6 Data Carousel",
    "Metadata carried in ISO/IEC 13818-6 Object Carousel",
    "Metadata carried in ISO/IEC 13818-6 Synchronized download protocol",
    // ^ 0x19
    "MPEG-2 IPMP Stream",
    "AVC video stream as defined in ITU-T Rec. H.264",
    "ISO/IEC 14496-3 Audio",
    "ISO/IEC 14496-17 Text",
    "ISO/IEC 23002-3 auxiliary video stream",
    "SVC video sub-stream as defined in ITU-T H.264 Annex G",
    // ^ 0x1F
    "MVC video sub-stream as defined in ITU-T H.264 Annex H",
    "Video stream conforming to one or more profiles as defined in ITU-T T.800",
    "Additional 3D View ITU-T H.262",
    "Additional 3D View ITU-T H.264",
    "HEVC video stream as defined in ITU-T Rec. H.265",
    "HEVC temporal video subset as defined in ITU-T Rec. H.265",
    "MVCD video subbitstream as defined in ITU-T Rec. H.264",
    "Timeline and External Media Information Stream",
    "HEVC enhancement sub partition as defined in ITU-T Rec. H.265",
    "HEVC temporal enhancement sub partition as defined in ITU-T Rec. H.265",
    // ^ 0x29
    "HEVC enhancement sub partition as defined in ITU-T Rec. H.265",
    "HEVC temporal enhancement sub partition as defined in ITU-T Rec. H.265",
    "Green access units carried in sections",
    "ISO/IEC 23008-3 MHAS main audio",
    "ISO/IEC 23008-3 MHAS auxiliary audio",
    "Quality access units carried in sections",
    // ^ 0x2F
];

/// Returns the ISO/IEC 13818-1 description for a PMT `stream_type` byte
/// (`ISO13818_1_Get_StreamType_Description`).
pub const fn iso13818_1_get_stream_type_description(i_type: u8) -> &'static str {
    if i_type <= 0x2F {
        ISO13818_1_STREAMSTYPES_DESCS[i_type as usize]
    } else if i_type >= 0x0F && i_type < 0x7F {
        ISO13818_1_STREAMSTYPES_DESCS[0]
    } else if i_type == 0x7F {
        ISO13818_1_STREAMSTYPES_DESCS[0x1A]
    } else {
        ISO13818_1_OTHER_DESCS[1]
    }
}

/// ISO/IEC 13818-1 descriptor tag descriptions (`0x00..=0x38`,
/// `ISO13818_1_descriptors_descs`).
pub const ISO13818_1_DESCRIPTORS_DESCS: [&str; 57] = [
    "Reserved",
    "Forbidden",
    "Video Stream",
    "Audio Stream",
    "Hierarchy",
    "Registration",
    "Data Stream Alignment",
    "Target Background Grid",
    "Video Window",
    // ^ 0x08
    "CA",
    "ISO 639 Language",
    "System Clock",
    "Multiplex Buffer Utilization",
    "Copyright",
    "Maximum Bitrate",
    "Private Data Indicator",
    // ^ 0x0F
    "Smoothing Buffer",
    "STD",
    "IBP",
    "DSM CC Carousel Identifier",
    "DSM CC Association Tag",
    "DSM CC Deferred Association Tag",
    "DSM CC Reserved",
    "DSM CC NPT Reference",
    "DSM CC NPT Endpoint",
    "DSM CC Stream Mode",
    // ^ 0x19
    "DSM CC Stream Event",
    "MPEG-4 Video",
    "MPEG-4 Audio",
    "IOD",
    "SL",
    "FMC",
    // ^ 0x1F
    "External ES ID",
    "MuxCode",
    "FmxBufferSize",
    "MultiplexBuffer",
    // ^ 0x23
    "Content Labeling",
    "Metadata Pointer",
    "Metadata",
    "Metadata STD",
    "AVC Video",
    "IPMP",
    "AVC Timing and HRD",
    "MPEG-2 AAC Audio",
    "FlexMux Timing",
    // ^ 0x2C
    "MPEG-4 Text",
    "MPEG-4 Audio Extension",
    "Auxiliary Video Stream",
    "SVC Extension",
    "MVC Extension",
    "J2K Video",
    "MVC Operation Point",
    "MPEG-2 Stereoscopic Video Format",
    "Stereoscopic Program Info",
    "Stereoscopic Video Info",
    "Transport profile",
    "HEVC video",
    // ^ 0x38
];

/// Returns the ISO/IEC 13818-1 description for a descriptor tag byte
/// (`ISO13818_1_Get_Descriptor_Description`).
///
/// Mirrors the upstream `< 0x38` bounds check: tags `0x00..=0x37` return the
/// corresponding entry in `ISO13818_1_DESCRIPTORS_DESCS`, while `0x38..=0xFF`
/// return `"User Private"` (`ISO13818_1_OTHER_DESCS[1]`).
pub const fn iso13818_1_get_descriptor_description(i_desc: u8) -> &'static str {
    if i_desc < 0x38 {
        ISO13818_1_DESCRIPTORS_DESCS[i_desc as usize]
    } else {
        ISO13818_1_OTHER_DESCS[1]
    }
}

/// ARIB STD-B10 / TR-B14 PMT descriptor entry.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AribB10PmtDescriptorDesc {
    pub id: u8,
    pub desc: &'static str,
}

/// Known ARIB B-10 PMT descriptor descriptions (`ARIB_B10_PMT_Descriptors_descs`,
/// from ARIB TR-B14).
pub const ARIB_B10_PMT_DESCRIPTORS_DESCS: [AribB10PmtDescriptorDesc; 5] = [
    AribB10PmtDescriptorDesc {
        id: 0xC1,
        desc: "Digital copy control",
    },
    AribB10PmtDescriptorDesc {
        id: 0xDE,
        desc: "Content availability",
    },
    AribB10PmtDescriptorDesc {
        id: 0xF6,
        desc: "Access Control",
    },
    AribB10PmtDescriptorDesc {
        id: 0xFC,
        desc: "Emergency Information",
    },
    AribB10PmtDescriptorDesc {
        id: 0xFD,
        desc: "Source Coding",
    },
];

/// Returns the ARIB B-10 PMT descriptor description for `i_desc`, or `None` if
/// the descriptor tag is not in `ARIB_B10_PMT_DESCRIPTORS_DESCS`
/// (`ARIB_B10_Get_PMT_Descriptor_Description`).
pub const fn arib_b10_get_pmt_descriptor_description(i_desc: u8) -> Option<&'static str> {
    let mut i = 0;
    while i < ARIB_B10_PMT_DESCRIPTORS_DESCS.len() {
        if ARIB_B10_PMT_DESCRIPTORS_DESCS[i].id == i_desc {
            return Some(ARIB_B10_PMT_DESCRIPTORS_DESCS[i].desc);
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_type_descriptions_cover_all_ranges() {
        assert_eq!(iso13818_1_get_stream_type_description(0x00), "ISO/IEC Reserved");
        assert_eq!(
            iso13818_1_get_stream_type_description(0x1B),
            "AVC video stream as defined in ITU-T Rec. H.264"
        );
        assert_eq!(
            iso13818_1_get_stream_type_description(0x24),
            "HEVC video stream as defined in ITU-T Rec. H.265"
        );
        assert_eq!(
            iso13818_1_get_stream_type_description(0x2F),
            "Quality access units carried in sections"
        );
        assert_eq!(iso13818_1_get_stream_type_description(0x30), "ISO/IEC Reserved");
        assert_eq!(iso13818_1_get_stream_type_description(0x7E), "ISO/IEC Reserved");
        assert_eq!(iso13818_1_get_stream_type_description(0x7F), "MPEG-2 IPMP Stream");
        assert_eq!(iso13818_1_get_stream_type_description(0x80), "User Private");
        assert_eq!(iso13818_1_get_stream_type_description(0xFF), "User Private");
    }

    #[test]
    fn descriptor_descriptions_match_upstream_bounds() {
        assert_eq!(iso13818_1_get_descriptor_description(0x00), "Reserved");
        assert_eq!(iso13818_1_get_descriptor_description(0x0A), "ISO 639 Language");
        assert_eq!(iso13818_1_get_descriptor_description(0x28), "AVC Video");
        assert_eq!(iso13818_1_get_descriptor_description(0x37), "Transport profile");
        assert_eq!(ISO13818_1_DESCRIPTORS_DESCS[0x38], "HEVC video");
        assert_eq!(iso13818_1_get_descriptor_description(0x38), "User Private");
        assert_eq!(iso13818_1_get_descriptor_description(0xFF), "User Private");
    }

    #[test]
    fn arib_b10_pmt_descriptors_lookup() {
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xC1),
            Some("Digital copy control")
        );
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xDE),
            Some("Content availability")
        );
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xF6),
            Some("Access Control")
        );
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xFC),
            Some("Emergency Information")
        );
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xFD),
            Some("Source Coding")
        );
        assert_eq!(arib_b10_get_pmt_descriptor_description(0x00), None);
        assert_eq!(arib_b10_get_pmt_descriptor_description(0xFF), None);
    }
}
