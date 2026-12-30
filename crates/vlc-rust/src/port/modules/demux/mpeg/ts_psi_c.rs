//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psi.c` (and its companion
//! header/string definitions from `ts_psi.h`, `ts_strings.h`, `ts_descriptions.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/demux/mpeg/ts_psi.c`, ~2418 LOC)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements MPEG-2 Transport Stream PSI (PAT/PMT) callback handling,
//! standard probing (MPEG/DVB/ARIB/ATSC/Blu-ray HDMV), elementary stream descriptor
//! parsing (ISO 639, ISO 14496 SL/FMC, AVC, JPEG-2000, TTML, Opus, Teletext,
//! DVB Subtitles, ID3 metadata), EN 50221 CA PMT construction, and manual `user_pmt`
//! parsing in 100% safe pure Rust.

use std::fmt;

use crate::prelude::*;

// ============================================================================
// Constants & Codec FourCCs
// ============================================================================

pub const TS_USER_PMT_NUMBER: i32 = 0;
pub const TS_PSI_PAT_PID: u16 = 0x00;
pub const TS_SI_SDT_PID: u16 = 0x11;
pub const ATSC_BASE_PID: u16 = 0x1FFB;

pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

pub const PROFILE_DTS_HD: i32 = 1;

pub const METADATA_IDENTIFIER_ID3: VlcFourcc = VlcFourcc::from_bytes(*b"ID3 ");

pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc ");
pub const VLC_CODEC_MPEGH: VlcFourcc = VlcFourcc::from_bytes(*b"mha1");
pub const VLC_CODEC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_AC4: VlcFourcc = VlcFourcc::from_bytes(*b"ac-4");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_SDDS: VlcFourcc = VlcFourcc::from_bytes(*b"sdds");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");
pub const VLC_CODEC_302M: VlcFourcc = VlcFourcc::from_bytes(*b"302m");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"vc-1");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_WIDI_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_BD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"bpcm");
pub const VLC_CODEC_BD_PG: VlcFourcc = VlcFourcc::from_bytes(*b"bdpg");
pub const VLC_CODEC_BD_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"bdtx");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_TTML_TS: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");
pub const VLC_CODEC_SCTE_18: VlcFourcc = VlcFourcc::from_bytes(*b"sc18");
pub const VLC_CODEC_SCTE_27: VlcFourcc = VlcFourcc::from_bytes(*b"sc27");

pub const SCTE18_DESCRIPTION: &str = "SCTE-18 Emergency Alert System";

// Audio track descriptions (`ts_descriptions.h`)
pub const DESC_CLEAN_EFFECTS: &str = "clean effects";
pub const DESC_VISUAL_IMPAIRED_COMMENTS: &str = "visual impaired commentary";
pub const DESC_MAIN_AUDIO: &str = "Main audio";
pub const DESC_AUDIO_DESC_VISUALLY_IMPAIRED: &str = "Audio description for the visually impaired";
pub const DESC_CLEAN_AUDIO_HEARING_IMPAIRED: &str = "Clean audio for the hearing impaired";
pub const DESC_SPOKEN_SUBTITLES_VISUAL_IMP: &str = "Spoken subtitles for the visually impaired";

// SPU track descriptions (`ts_descriptions.h`)
pub const DESC_TELETEXT: &str = "Teletext";
pub const DESC_TELETEXT_SUBTITLES: &str = "Teletext subtitles";
pub const DESC_TELETEXT_ADDTNL_INFO: &str = "Teletext: additional information";
pub const DESC_TELETEXT_SCHEDULE: &str = "Teletext: program schedule";
pub const DESC_TELETEXT_SUBS_HEARING_IMPAIRED: &str = "Teletext subtitles: hearing impaired";

pub const DESC_SUBS_SAME_LANG: &str = "Same language dialogues";
pub const DESC_SUBS_FOREIGN_LANG: &str = "Foreign language dialogues";
pub const DESC_SUBS_ALL_LANG: &str = "All dialogues";
pub const DESC_SUBS_HEARING_IMPAIRED: &str = "Description for the hearing impaired";
pub const DESC_SUBS_AUDIO_DESCRIPTION_TRANS: &str = "Transcripted audio description";
pub const DESC_SUBS_COMMENTARY: &str = "Commentary";

const TELETEXT_TYPES: [&str; 6] = [
    "",
    DESC_TELETEXT,
    DESC_TELETEXT_SUBTITLES,
    DESC_TELETEXT_ADDTNL_INFO,
    DESC_TELETEXT_SCHEDULE,
    DESC_TELETEXT_SUBS_HEARING_IMPAIRED,
];

// ============================================================================
// ISO 13818-1 & ARIB B10 Description Tables (`ts_strings.h`)
// ============================================================================

const ISO13818_1_OTHER_DESCS: [&str; 2] = [
    "ISO/IEC 13818-1 Reserved",
    "User Private",
];

const ISO13818_1_STREAM_TYPE_DESCS: [&str; 48] = [
    "ISO/IEC Reserved",
    "ISO/IEC 11172 Video",
    "ISO/IEC 13818-2 Video or ISO/IEC 11172-2 constrained parameter video stream",
    "ISO/IEC 11172 Audio",
    "ISO/IEC 13818-3 Audio",
    "ISO/IEC 13818-1 private_sections",
    "ISO/IEC 13818-1 PES packets containing private data",
    "ISO/IEC 13522 MHEG",
    "ISO/IEC 13818-1 Annex A DSM CC",
    "ITU-T Rec. H.222.1",
    "ISO/IEC 13818-6 type A",
    "ISO/IEC 13818-6 type B",
    "ISO/IEC 13818-6 type C",
    "ISO/IEC 13818-6 type D",
    "ISO/IEC 13818-1 auxiliary",
    "ISO/IEC 13818-7 Audio with ADTS transport",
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
    "MPEG-2 IPMP Stream",
    "AVC video stream as defined in ITU-T Rec. H.264",
    "ISO/IEC 14496-3 Audio",
    "ISO/IEC 14496-17 Text",
    "ISO/IEC 23002-3 auxiliary video stream",
    "SVC video sub-stream as defined in ITU-T H.264 Annex G",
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
    "HEVC enhancement sub partition as defined in ITU-T Rec. H.265",
    "HEVC temporal enhancement sub partition as defined in ITU-T Rec. H.265",
    "Green access units carried in sections",
    "ISO/IEC 23008-3 MHAS main audio",
    "ISO/IEC 23008-3 MHAS auxiliary audio",
    "Quality access units carried in sections",
];

const ISO13818_1_DESCRIPTOR_DESCS: [&str; 56] = [
    "Reserved",
    "Forbidden",
    "Video Stream",
    "Audio Stream",
    "Hierarchy",
    "Registration",
    "Data Stream Alignment",
    "Target Background Grid",
    "Video Window",
    "CA",
    "ISO 639 Language",
    "System Clock",
    "Multiplex Buffer Utilization",
    "Copyright",
    "Maximum Bitrate",
    "Private Data Indicator",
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
    "DSM CC Stream Event",
    "MPEG-4 Video",
    "MPEG-4 Audio",
    "IOD",
    "SL",
    "FMC",
    "External ES ID",
    "MuxCode",
    "FmxBufferSize",
    "MultiplexBuffer",
    "Content Labeling",
    "Metadata Pointer",
    "Metadata",
    "Metadata STD",
    "AVC Video",
    "IPMP",
    "AVC Timing and HRD",
    "MPEG-2 AAC Audio",
    "FlexMux Timing",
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
];

const ARIB_B10_PMT_DESCRIPTORS: [(u8, &str); 5] = [
    (0xC1, "Digital copy control"),
    (0xDE, "Content availability"),
    (0xF6, "Access Control"),
    (0xFC, "Emergency Information"),
    (0xFD, "Source Coding"),
];

pub fn iso13818_1_get_stream_type_description(stream_type: u8) -> &'static str {
    if (stream_type as usize) <= 0x2F {
        ISO13818_1_STREAM_TYPE_DESCS[stream_type as usize]
    } else if stream_type < 0x7F {
        ISO13818_1_STREAM_TYPE_DESCS[0]
    } else if stream_type == 0x7F {
        ISO13818_1_STREAM_TYPE_DESCS[0x1A]
    } else {
        ISO13818_1_OTHER_DESCS[1]
    }
}

pub fn iso13818_1_get_descriptor_description(desc_tag: u8) -> &'static str {
    if (desc_tag as usize) < 0x38 {
        ISO13818_1_DESCRIPTOR_DESCS[desc_tag as usize]
    } else {
        ISO13818_1_OTHER_DESCS[1]
    }
}

pub fn arib_b10_get_pmt_descriptor_description(desc_tag: u8) -> Option<&'static str> {
    ARIB_B10_PMT_DESCRIPTORS
        .iter()
        .find(|&&(id, _)| id == desc_tag)
        .map(|&(_, desc)| desc)
}

// ============================================================================
// Core Enumerations & Descriptor / PSI Data Types
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPmtRegistrationType {
    #[default]
    None = 0,
    Bluray,
    Atsc,
    Arib,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsStandard {
    #[default]
    Auto = 0,
    Mpeg,
    Dvb,
    Arib,
    Atsc,
    Tdmb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsTransportType {
    #[default]
    Pes,
    Sections,
    Ignore,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free = 0,
    Cat,
    Pat,
    Pmt,
    Stream,
    Si,
    Psip,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsProgramSelType {
    #[default]
    AutoDefault,
    List,
    All,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsEsCreation {
    #[default]
    DelayEs,
    CreateEs,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    StereoSbs,
    StereoTb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Srgb,
    Bt601_625,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Srgb,
    Smpte170,
    Bt709,
    Bt2020,
    SmpteSt2084,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Srgb,
    Bt601,
    Bt709,
    Bt2020,
}

pub const FLAG_SEEN: u8 = 1;
pub const FLAG_SCRAMBLED: u8 = 2;
pub const FLAG_FILTERED: u8 = 4;

// ============================================================================
// DVBPSI-Compatible Section/Descriptor Models
// ============================================================================

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiDescriptor {
    pub tag: u8,
    pub data: Vec<u8>,
}

impl DvbpsiDescriptor {
    pub fn new(tag: u8, data: Vec<u8>) -> Self {
        Self { tag, data }
    }

    pub fn length(&self) -> usize {
        self.data.len()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiPatProgram {
    pub number: u16,
    pub pid: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiPat {
    pub ts_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub programs: Vec<DvbpsiPatProgram>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiPmtEs {
    pub stream_type: u8,
    pub pid: u16,
    pub descriptors: Vec<DvbpsiDescriptor>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiPmt {
    pub program_number: u16,
    pub version: u8,
    pub current_next: bool,
    pub pcr_pid: u16,
    pub descriptors: Vec<DvbpsiDescriptor>,
    pub es_list: Vec<DvbpsiPmtEs>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiCaDr {
    pub ca_system_id: u16,
    pub ca_pid: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiStreamIdentifierDr {
    pub component_tag: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiIso639Entry {
    pub iso_639_code: [u8; 3],
    pub audio_type: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiIso639Dr {
    pub codes: Vec<DvbpsiIso639Entry>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiMaxBitrateDr {
    pub max_bitrate: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiVStreamDr {
    pub multiple_frame_rate: bool,
    pub frame_rate_code: u8,
    pub mpeg2: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiTeletextPage {
    pub iso6392_language_code: [u8; 3],
    pub teletext_type: u8,
    pub teletext_magazine_number: u8,
    pub teletext_page_number: u8,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiTeletextDr {
    pub pages: Vec<DvbpsiTeletextPage>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvbpsiSubtitle {
    pub iso6392_language_code: [u8; 3],
    pub subtitling_type: u8,
    pub composition_page_id: u16,
    pub ancillary_page_id: u16,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DvbpsiSubtitlingDr {
    pub subtitles: Vec<DvbpsiSubtitle>,
}

pub fn dvbpsi_decode_ca_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiCaDr> {
    if dr.tag != 0x09 || dr.data.len() < 4 {
        return None;
    }
    let ca_system_id = u16::from_be_bytes([dr.data[0], dr.data[1]]);
    let ca_pid = u16::from_be_bytes([dr.data[2], dr.data[3]]) & 0x1FFF;
    Some(DvbpsiCaDr {
        ca_system_id,
        ca_pid,
    })
}

pub fn dvbpsi_decode_stream_identifier_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiStreamIdentifierDr> {
    if dr.tag != 0x52 || dr.data.is_empty() {
        return None;
    }
    Some(DvbpsiStreamIdentifierDr {
        component_tag: dr.data[0],
    })
}

pub fn dvbpsi_decode_iso639_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiIso639Dr> {
    if dr.tag != 0x0a || dr.data.len() < 4 || dr.data.len() % 4 != 0 {
        return None;
    }
    let mut codes = Vec::with_capacity(dr.data.len() / 4);
    for chunk in dr.data.chunks_exact(4) {
        codes.push(DvbpsiIso639Entry {
            iso_639_code: [chunk[0], chunk[1], chunk[2]],
            audio_type: chunk[3],
        });
    }
    Some(DvbpsiIso639Dr { codes })
}

pub fn dvbpsi_decode_max_bitrate_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiMaxBitrateDr> {
    if dr.tag != 0x0E || dr.data.len() < 3 {
        return None;
    }
    let val = (((dr.data[0] & 0x3F) as u32) << 16)
        | ((dr.data[1] as u32) << 8)
        | (dr.data[2] as u32);
    Some(DvbpsiMaxBitrateDr { max_bitrate: val })
}

pub fn dvbpsi_decode_vstream_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiVStreamDr> {
    if dr.tag != 0x02 || dr.data.is_empty() {
        return None;
    }
    let b0 = dr.data[0];
    let multiple_frame_rate = (b0 & 0x80) != 0;
    let frame_rate_code = (b0 >> 3) & 0x0F;
    let mpeg2 = (b0 & 0x04) == 0;
    Some(DvbpsiVStreamDr {
        multiple_frame_rate,
        frame_rate_code,
        mpeg2,
    })
}

pub fn dvbpsi_decode_teletext_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiTeletextDr> {
    if (dr.tag != 0x46 && dr.tag != 0x56) || dr.data.len() % 5 != 0 {
        return None;
    }
    let mut pages = Vec::with_capacity(dr.data.len() / 5);
    for chunk in dr.data.chunks_exact(5) {
        pages.push(DvbpsiTeletextPage {
            iso6392_language_code: [chunk[0], chunk[1], chunk[2]],
            teletext_type: (chunk[3] >> 3) & 0x1F,
            teletext_magazine_number: chunk[3] & 0x07,
            teletext_page_number: chunk[4],
        });
    }
    Some(DvbpsiTeletextDr { pages })
}

pub fn dvbpsi_decode_subtitling_dr(dr: &DvbpsiDescriptor) -> Option<DvbpsiSubtitlingDr> {
    if dr.tag != 0x59 || dr.data.len() % 8 != 0 {
        return None;
    }
    let mut subtitles = Vec::with_capacity(dr.data.len() / 8);
    for chunk in dr.data.chunks_exact(8) {
        subtitles.push(DvbpsiSubtitle {
            iso6392_language_code: [chunk[0], chunk[1], chunk[2]],
            subtitling_type: chunk[3],
            composition_page_id: u16::from_be_bytes([chunk[4], chunk[5]]),
            ancillary_page_id: u16::from_be_bytes([chunk[6], chunk[7]]),
        });
    }
    Some(DvbpsiSubtitlingDr { subtitles })
}

// ============================================================================
// ES Format & Stream Model
// ============================================================================

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ExtraLanguage {
    pub language: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub multiview_mode: VideoMultiviewMode,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TeletextSubsFormat {
    pub magazine: i32,
    pub page: i32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DvbSubsFormat {
    pub id: i32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SubsFormat {
    pub teletext: TeletextSubsFormat,
    pub dvb: DvbSubsFormat,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub bitrate: u32,
    pub priority: i32,
    pub group: i32,
    pub id: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra_languages: Vec<ExtraLanguage>,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
    }

    pub fn is_similar(&self, other: &Self) -> bool {
        self.cat == other.cat
            && self.codec == other.codec
            && self.profile == other.profile
            && self.level == other.level
            && self.video.width == other.video.width
            && self.video.height == other.video.height
            && self.audio.channels == other.audio.channels
            && self.audio.rate == other.audio.rate
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsMetadata {
    pub service_id: u8,
    pub application_format_identifier: VlcFourcc,
    pub format_identifier: VlcFourcc,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TsEs {
    pub program_number: i32,
    pub fmt: EsFormat,
    pub es_id: Option<usize>,
    pub sl_es_id: u16,
    pub extra_es: Vec<TsEs>,
    pub interlaced: bool,
    pub metadata: EsMetadata,
}

impl TsEs {
    pub fn new(program_number: i32) -> Self {
        Self {
            program_number,
            ..Self::default()
        }
    }

    pub fn count_extra(&self) -> usize {
        self.extra_es.len()
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StreamProcessorKind {
    #[default]
    None,
    Sl,
    MetadataId3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SectionHandlerEntry {
    pub table_id: u8,
    pub table_id_ext: u16,
    pub kind: SectionHandlerKind,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SectionHandlerKind {
    SlPackets,
    Scte27,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TsStream {
    pub es: TsEs,
    pub shared_es: Vec<TsEs>,
    pub stream_type: u8,
    pub transport: TsTransportType,
    pub always_receive: bool,
    pub processor: StreamProcessorKind,
    pub sections: Vec<SectionHandlerEntry>,
}

impl TsStream {
    pub fn new(program_number: i32) -> Self {
        Self {
            es: TsEs::new(program_number),
            processor: StreamProcessorKind::None,
            ..Self::default()
        }
    }

    pub fn add_extra_es(&mut self, mut extra: TsEs, append_to_primary_extra: bool) {
        if append_to_primary_extra {
            self.es.extra_es.push(extra);
        } else {
            extra.program_number = extra.fmt.group;
            self.shared_es.push(extra);
        }
    }

    pub fn find_es(&self, program_number: i32) -> Option<&TsEs> {
        if self.es.program_number == program_number {
            return Some(&self.es);
        }
        self.shared_es
            .iter()
            .find(|e| e.program_number == program_number)
    }

    pub fn find_es_mut(&mut self, program_number: i32) -> Option<&mut TsEs> {
        if self.es.program_number == program_number {
            return Some(&mut self.es);
        }
        self.shared_es
            .iter_mut()
            .find(|e| e.program_number == program_number)
    }
}

// ============================================================================
// EN 50221 CA PMT Info & MPEG-4 IOD Stubs
// ============================================================================

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct En50221CapmtEsInfo {
    pub stream_type: u8,
    pub es_pid: u16,
    pub ca_descriptors: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct En50221CapmtInfo {
    pub version: u8,
    pub program_number: u16,
    pub ca_descriptors: Vec<Vec<u8>>,
    pub es_list: Vec<En50221CapmtEsInfo>,
}

impl En50221CapmtInfo {
    pub fn new(version: u8, program_number: u16) -> Self {
        Self {
            version,
            program_number,
            ca_descriptors: Vec::new(),
            es_list: Vec::new(),
        }
    }

    pub fn add_ca_descriptor(&mut self, data: &[u8]) {
        self.ca_descriptors.push(data.to_vec());
    }

    pub fn add_es(&mut self, stream_type: u8, es_pid: u16) -> usize {
        self.es_list.push(En50221CapmtEsInfo {
            stream_type,
            es_pid,
            ca_descriptors: Vec::new(),
        });
        self.es_list.len() - 1
    }

    pub fn add_es_ca_descriptor(&mut self, es_idx: usize, data: &[u8]) {
        if let Some(es) = self.es_list.get_mut(es_idx) {
            es.ca_descriptors.push(data.to_vec());
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OdDescriptor {
    pub raw: Vec<u8>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mpeg4DecoderDescriptor {
    pub object_type_indication: u8,
    pub stream_type: u8,
    pub dsi: Vec<u8>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsMpeg4Descriptor {
    pub es_id: u16,
    pub ok: bool,
    pub dec_descr: Mpeg4DecoderDescriptor,
}

// ============================================================================
// PSI Context, PAT, PMT, PID, and Demux State
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PsiDecoderRole {
    None,
    Pat,
    Pmt(u16),
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TsPsiContext {
    pub decoder_role: Option<PsiDecoderRole>,
    pub capmt: Option<En50221CapmtInfo>,
    pub section_buffer: Vec<u8>,
    pub last_packet_cc: Option<u8>,
}

impl TsPsiContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_decoder_present(&self) -> bool {
        matches!(
            self.decoder_role,
            Some(PsiDecoderRole::Pat) | Some(PsiDecoderRole::Pmt(_))
        )
    }

    pub fn detach(&mut self) {
        self.decoder_role = None;
    }
}

pub fn ts_psi_context_new() -> TsPsiContext {
    TsPsiContext::new()
}

pub fn ts_psi_context_delete(ctx: &mut TsPsiContext) {
    if ctx.is_decoder_present() {
        ctx.detach();
    }
    ctx.capmt = None;
    ctx.section_buffer.clear();
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPat {
    pub ctx: TsPsiContext,
    pub version: i32,
    pub ts_id: i32,
    pub generated: bool,
    pub programs: Vec<u16>,
}

impl Default for TsPat {
    fn default() -> Self {
        Self {
            ctx: TsPsiContext::new(),
            version: -1,
            ts_id: -1,
            generated: false,
            programs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPcrState {
    pub current: VlcTick,
    pub first: VlcTick,
    pub first_dts: VlcTick,
    pub pcr_offset: VlcTick,
    pub disable: bool,
    pub fix_done: bool,
}

impl Default for TsPcrState {
    fn default() -> Self {
        Self {
            current: VLC_TICK_INVALID,
            first: VLC_TICK_INVALID,
            first_dts: VLC_TICK_INVALID,
            pcr_offset: 0,
            disable: false,
            fix_done: false,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPmt {
    pub ctx: TsPsiContext,
    pub version: i32,
    pub number: i32,
    pub pid_pcr: i32,
    pub selected: bool,
    pub iod: Option<OdDescriptor>,
    pub mpeg4_descs: Vec<EsMpeg4Descriptor>,
    pub e_streams: Vec<u16>,
    pub atsc_si_base_pid: Option<u16>,
    pub si_sdt_pid: Option<u16>,
    pub pcr: TsPcrState,
    pub last_dts: VlcTick,
    pub last_dts_probed: bool,
}

impl Default for TsPmt {
    fn default() -> Self {
        Self {
            ctx: TsPsiContext::new(),
            version: -1,
            number: 0,
            pid_pcr: -1,
            selected: false,
            iod: None,
            mpeg4_descs: Vec::new(),
            e_streams: Vec::new(),
            atsc_si_base_pid: None,
            si_sdt_pid: None,
            pcr: TsPcrState::default(),
            last_dts: VLC_TICK_INVALID,
            last_dts_probed: false,
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TsPid {
    pub pid: u16,
    pub flags: u8,
    pub pid_type: TsPidType,
    pub refcount: u16,
    pub pat: Option<TsPat>,
    pub pmt: Option<TsPmt>,
    pub stream: Option<TsStream>,
}

impl TsPid {
    pub fn new(pid: u16) -> Self {
        Self {
            pid,
            ..Self::default()
        }
    }

    pub fn seen(&self) -> bool {
        (self.flags & FLAG_SEEN) != 0
    }
}

#[derive(Debug, Clone)]
pub struct TsDemuxState {
    pub standard: TsStandard,
    pub user_pmt: bool,
    pub pmt_es_count: usize,
    pub es_creation: TsEsCreation,
    pub es_id_pid: bool,
    pub split_es: bool,
    pub trust_pcr: bool,
    pub can_fast_seek: bool,
    pub seltype: TsProgramSelType,
    pub programs: Vec<i32>,
    pub default_selection: bool,
    pub patfix_pcr_has_no_pcr_field: bool,
    pub aribcam_attached: bool,
    pub es_out_group: Option<i32>,
    pub pids: std::collections::BTreeMap<u16, TsPid>,
    pub logs: Vec<String>,
    pub sent_capmts: Vec<En50221CapmtInfo>,
}

impl Default for TsDemuxState {
    fn default() -> Self {
        let mut pids = std::collections::BTreeMap::new();
        let mut pat_pid = TsPid::new(TS_PSI_PAT_PID);
        pat_pid.pid_type = TsPidType::Pat;
        pat_pid.pat = Some(TsPat::default());
        pids.insert(TS_PSI_PAT_PID, pat_pid);

        Self {
            standard: TsStandard::Auto,
            user_pmt: false,
            pmt_es_count: 0,
            es_creation: TsEsCreation::DelayEs,
            es_id_pid: true,
            split_es: true,
            trust_pcr: true,
            can_fast_seek: false,
            seltype: TsProgramSelType::AutoDefault,
            programs: Vec::new(),
            default_selection: false,
            patfix_pcr_has_no_pcr_field: false,
            aribcam_attached: false,
            es_out_group: None,
            pids,
            logs: Vec::new(),
            sent_capmts: Vec::new(),
        }
    }
}

impl TsDemuxState {
    pub fn get_pid(&mut self, pid: u16) -> &mut TsPid {
        self.pids.entry(pid).or_insert_with(|| TsPid::new(pid))
    }

    pub fn peek_pid(&self, pid: u16) -> Option<&TsPid> {
        self.pids.get(&pid)
    }

    pub fn is_program_selected(&self, pgrm: i32) -> bool {
        match self.seltype {
            TsProgramSelType::All => true,
            TsProgramSelType::AutoDefault | TsProgramSelType::List => self.programs.contains(&pgrm),
        }
    }

    pub fn set_pid_filter(&mut self, pid: u16, filtered: bool) {
        let entry = self.get_pid(pid);
        if filtered {
            entry.flags |= FLAG_FILTERED;
        } else {
            entry.flags &= !FLAG_FILTERED;
        }
    }

    pub fn pid_setup(&mut self, pid_type: TsPidType, pid: u16) -> bool {
        let entry = self.get_pid(pid);
        if entry.pid_type == pid_type {
            entry.refcount = entry.refcount.saturating_add(1);
            return true;
        }
        if entry.pid_type != TsPidType::Free {
            return false;
        }
        entry.pid_type = pid_type;
        entry.refcount = 1;
        match pid_type {
            TsPidType::Pat => {
                if entry.pat.is_none() {
                    entry.pat = Some(TsPat::default());
                }
            }
            TsPidType::Pmt => {
                if entry.pmt.is_none() {
                    entry.pmt = Some(TsPmt::default());
                }
            }
            TsPidType::Stream => {
                if entry.stream.is_none() {
                    entry.stream = Some(TsStream::default());
                }
            }
            TsPidType::Cat | TsPidType::Si | TsPidType::Psip | TsPidType::Free => {}
        }
        true
    }

    pub fn pid_release(&mut self, pid: u16) {
        if let Some(entry) = self.pids.get_mut(&pid) {
            if entry.refcount > 1 {
                entry.refcount -= 1;
            } else {
                entry.refcount = 0;
                entry.pid_type = TsPidType::Free;
                entry.flags &= !FLAG_FILTERED;
                entry.pmt = None;
                entry.stream = None;
            }
        }
    }

    pub fn change_standard(&mut self, new_std: TsStandard) {
        self.standard = new_std;
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

// ============================================================================
// PAT Validation & Callback (`PATCheck`, `PATCallBack`)
// ============================================================================

/// Validates that a decoded PAT does not repeat the same PMT PID consecutively
/// (Dreambox stream quirk check).
pub fn pat_check(pat: &DvbpsiPat) -> VlcResult<()> {
    let mut prev_pid: Option<u16> = None;
    for prog in &pat.programs {
        if Some(prog.pid) == prev_pid {
            return Err(VlcError::Generic(format!(
                "PAT check failed: duplicate program pid {}",
                prog.pid
            )));
        }
        prev_pid = Some(prog.pid);
    }
    Ok(())
}

/// Processes a decoded PAT table against `TsDemuxState`.
pub fn pat_callback(demux: &mut TsDemuxState, pat_table: &DvbpsiPat) -> VlcResult<()> {
    {
        let pat_pid = demux.get_pid(TS_PSI_PAT_PID);
        pat_pid.flags |= FLAG_SEEN;
        if pat_pid.pid_type != TsPidType::Pat {
            demux.log_dbg("PATCallBack called on invalid pid");
            return Err(VlcError::InvalidArg("PAT PID does not hold PAT".into()));
        }
    }

    let (pat_generated, pat_version, pat_ts_id) = {
        let pat = demux
            .peek_pid(TS_PSI_PAT_PID)
            .and_then(|p| p.pat.as_ref())
            .ok_or_else(|| VlcError::InvalidArg("Missing PAT state".into()))?;
        (pat.generated, pat.version, pat.ts_id)
    };

    let (effective_version, effective_ts_id) = if pat_generated {
        if let Some(pat) = demux.get_pid(TS_PSI_PAT_PID).pat.as_mut() {
            pat.generated = false;
            pat.version = -1;
            pat.ts_id = -1;
        }
        demux.log_dbg("Replacing generated PAT with one received from stream");
        (-1, -1)
    } else {
        (pat_version, pat_ts_id)
    };

    if (effective_version != -1 && i32::from(pat_table.version) == effective_version)
        || (effective_ts_id != -1 && i32::from(pat_table.ts_id) != effective_ts_id)
    {
        return Ok(());
    }

    if !pat_table.current_next || demux.user_pmt {
        return Ok(());
    }
    if let Err(err) = pat_check(pat_table) {
        demux.log_dbg(format!("{err}"));
        return Err(err);
    }

    demux.log_dbg(format!(
        "new PAT ts_id={} version={} current_next={}",
        pat_table.ts_id, pat_table.version, pat_table.current_next
    ));

    let old_pmt_pids = demux
        .get_pid(TS_PSI_PAT_PID)
        .pat
        .as_mut()
        .map(|pat| std::mem::take(&mut pat.programs))
        .unwrap_or_default();

    let mut force_reselect = false;
    if !demux.programs.is_empty() && demux.seltype == TsProgramSelType::AutoDefault {
        force_reselect = true;
        for prog in &pat_table.programs {
            if demux.programs[0] == i32::from(prog.number) {
                force_reselect = false;
                break;
            }
        }
        if force_reselect {
            demux.programs.clear();
        }
    }

    for prog in &pat_table.programs {
        demux.log_dbg(format!("  * number={} pid={}", prog.number, prog.pid));
        if prog.number == 0 {
            continue;
        }

        let existing = demux
            .peek_pid(prog.pid)
            .is_some_and(|p| p.pid_type == TsPidType::Pmt);

        if !demux.pid_setup(TsPidType::Pmt, prog.pid) {
            demux.log_dbg(format!(
                "  * number={} pid={} (ignored)",
                prog.number, prog.pid
            ));
            continue;
        }

        let patfix_pcr_has_no_pcr_field = demux.patfix_pcr_has_no_pcr_field;
        let pmt_pid = demux.get_pid(prog.pid);
        if let Some(pmt) = pmt_pid.pmt.as_mut() {
            if !existing || pmt.number != i32::from(prog.number) {
                if existing && pmt.number != i32::from(prog.number) {
                    pmt.ctx.detach();
                }
                pmt.ctx.decoder_role = Some(PsiDecoderRole::Pmt(prog.number));
            }
            pmt.number = i32::from(prog.number);
            if pat_generated {
                pmt.pcr.disable = patfix_pcr_has_no_pcr_field;
            }
        }

        if let Some(pat) = demux.get_pid(TS_PSI_PAT_PID).pat.as_mut() {
            pat.programs.push(prog.pid);
        }

        if demux.programs.is_empty() || demux.is_program_selected(i32::from(prog.number)) {
            if demux.programs.is_empty() {
                demux.log_dbg(format!("temporary receiving program {}", prog.number));
                demux.default_selection = true;
                demux.programs.push(i32::from(prog.number));
            }
            demux.set_pid_filter(prog.pid, true);
            if demux.es_creation == TsEsCreation::DelayEs {
                demux.es_creation = TsEsCreation::CreateEs;
            }
        }
    }

    if let Some(pat) = demux.get_pid(TS_PSI_PAT_PID).pat.as_mut() {
        pat.version = i32::from(pat_table.version);
        pat.ts_id = i32::from(pat_table.ts_id);
    }

    for old_pid in old_pmt_pids {
        demux.pid_release(old_pid);
    }

    if force_reselect && !demux.programs.is_empty() {
        demux.es_out_group = Some(demux.programs[0]);
    }

    Ok(())
}

// ============================================================================
// PMT Descriptor & Registration Helpers
// ============================================================================

pub fn parse_pmt_registrations(
    standard: TsStandard,
    descriptors: &[DvbpsiDescriptor],
    pmt: &mut TsPmt,
    registration_type: &mut TsPmtRegistrationType,
) {
    let mut reg = *registration_type;
    let mut arib_score_flags: u8 = 0;

    const REGS: [([u8; 4], TsPmtRegistrationType); 3] = [
        (*b"HDMV", TsPmtRegistrationType::Bluray),
        (*b"HDPR", TsPmtRegistrationType::Bluray),
        (*b"GA94", TsPmtRegistrationType::Atsc),
    ];

    for dr in descriptors {
        match dr.tag {
            0x05 => {
                if dr.data.len() == 4 {
                    for &(rgs, rtype) in &REGS {
                        if dr.data.as_slice() == rgs {
                            reg = rtype;
                            break;
                        }
                    }
                }
            }
            0x09 => {
                if let Some(ca) = dvbpsi_decode_ca_dr(dr) {
                    if ca.ca_system_id == 0x05 {
                        arib_score_flags |= 1;
                    }
                }
            }
            0x1d => {
                pmt.iod = Some(OdDescriptor {
                    raw: dr.data.clone(),
                });
            }
            0xC1 => {
                arib_score_flags |= 1 << 2;
            }
            0xF6 => {
                arib_score_flags |= 1 << 1;
            }
            _ => {}
        }
    }

    if standard == TsStandard::Auto
        && reg == TsPmtRegistrationType::None
        && arib_score_flags == 0x07
    {
        reg = TsPmtRegistrationType::Arib;
    }

    *registration_type = reg;
}

pub fn parse_pmt_private_registrations(
    descriptors: &[DvbpsiDescriptor],
    standard: TsStandard,
) -> Vec<String> {
    let mut notes = Vec::new();
    for dr in descriptors {
        if dr.tag < 0x40 {
            continue;
        }
        match standard {
            TsStandard::Arib => {
                if let Some(desc) = arib_b10_get_pmt_descriptor_description(dr.tag) {
                    notes.push(format!("{} (0x{:x})", desc, dr.tag));
                } else {
                    notes.push(format!("Unknown Private (0x{:x})", dr.tag));
                }
            }
            TsStandard::Dvb | TsStandard::Auto => {
                if dr.tag == 0x88 {
                    notes.push("EACEM Simulcast HD".to_string());
                } else {
                    notes.push(format!("Unknown Private (0x{:x})", dr.tag));
                }
            }
            _ => {
                notes.push(format!("Unknown Private (0x{:x})", dr.tag));
            }
        }
    }
    notes
}

pub fn pmt_es_find_descriptor(es: &DvbpsiPmtEs, tag: u8) -> Option<&DvbpsiDescriptor> {
    es.descriptors.iter().find(|dr| dr.tag == tag)
}

pub fn pmt_es_has_registration(es: &DvbpsiPmtEs, tag: &[u8; 4]) -> bool {
    let Some(dr) = pmt_es_find_descriptor(es, 0x05) else {
        return false;
    };
    if dr.data.len() < 4 {
        return false;
    }
    &dr.data[..4] == tag
}

pub fn pmt_es_has_component_tag_between(es: &DvbpsiPmtEs, low: u8, high: u8) -> bool {
    let Some(dr) = pmt_es_find_descriptor(es, 0x52) else {
        return false;
    };
    let Some(si) = dvbpsi_decode_stream_identifier_dr(dr) else {
        return false;
    };
    si.component_tag >= low && si.component_tag <= high
}

pub fn probe_pmt_standard(pmt: &DvbpsiPmt) -> TsStandard {
    for es in &pmt.es_list {
        if es.stream_type == 0x06 {
            if let Some(dr) = pmt_es_find_descriptor(es, 0xFD) {
                if dr.data.len() >= 2 {
                    let data_component_id = u16::from_be_bytes([dr.data[0], dr.data[1]]);
                    if (data_component_id == 0x0008
                        && pmt_es_has_component_tag_between(es, 0x30, 0x37))
                        || (data_component_id == 0x0012
                            && pmt_es_has_component_tag_between(es, 0x87, 0x88))
                    {
                        return TsStandard::Arib;
                    }
                }
            }
        }
    }
    TsStandard::Auto
}

// ============================================================================
// Audio / ISO-639 / Standard ES Descriptor Setup
// ============================================================================

pub fn setup_audio_extended_descriptors(
    standard: TsStandard,
    es: &mut TsEs,
    dvbpsies: &DvbpsiPmtEs,
) {
    if standard == TsStandard::Auto || standard == TsStandard::Dvb {
        let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x7F) else {
            return;
        };
        if dr.data.len() > 1 && dr.data[0] == 0x06 {
            const EDITORIAL_CLASSIFICATION: [&str; 4] = [
                DESC_MAIN_AUDIO,
                DESC_AUDIO_DESC_VISUALLY_IMPAIRED,
                DESC_CLEAN_AUDIO_HEARING_IMPAIRED,
                DESC_SPOKEN_SUBTITLES_VISUAL_IMP,
            ];

            let audio_type = ((dr.data[1] & 0x7F) >> 2) as usize;
            if let Some(&desc) = EDITORIAL_CLASSIFICATION.get(audio_type) {
                es.fmt.description = Some(desc.to_string());
            }
            if audio_type == 0x00 {
                es.fmt.priority = ES_PRIORITY_SELECTABLE_MIN + 1;
            }
            if (dr.data[1] & 0x80) == 0x00 {
                es.fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
            }
            if (dr.data[1] & 0x01) != 0 && dr.data.len() >= 5 {
                es.fmt.language = Some(String::from_utf8_lossy(&dr.data[2..5]).into_owned());
            }
        }
    }
}

pub fn get_iso639_audio_type_desc(audio_type: u8) -> Option<&'static str> {
    const AUDIO_TYPES: [&str; 3] = [
        DESC_CLEAN_EFFECTS,
        DESC_CLEAN_AUDIO_HEARING_IMPAIRED,
        DESC_VISUAL_IMPAIRED_COMMENTS,
    ];
    if audio_type == 0 || (audio_type as usize) >= AUDIO_TYPES.len() {
        return None;
    }
    Some(AUDIO_TYPES[(audio_type - 1) as usize])
}

pub fn setup_iso639_descriptor(es: &mut TsEs, dr: &DvbpsiDescriptor) {
    let Some(decoded) = dvbpsi_decode_iso639_dr(dr) else {
        return;
    };
    let Some(first) = decoded.codes.first() else {
        return;
    };

    if es.fmt.language.is_none() {
        es.fmt.language = Some(String::from_utf8_lossy(&first.iso_639_code).into_owned());
    }
    let audio_type = first.audio_type;
    if es.fmt.description.is_none() {
        es.fmt.description = get_iso639_audio_type_desc(audio_type).map(str::to_string);
    }
    if audio_type == 0x00 {
        es.fmt.priority = ES_PRIORITY_SELECTABLE_MIN + 1;
    }

    if !es.fmt.extra_languages.is_empty() || decoded.codes.len() <= 1 {
        return;
    }

    for i in 0..(decoded.codes.len() - 1) {
        let lang_bytes = &decoded.codes[i + 1].iso_639_code;
        let desc = get_iso639_audio_type_desc(decoded.codes[i].audio_type).map(str::to_string);
        es.fmt.extra_languages.push(ExtraLanguage {
            language: Some(String::from_utf8_lossy(lang_bytes).into_owned()),
            description: desc,
        });
    }
}

pub fn setup_standard_es_descriptors(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    for dr in &dvbpsies.descriptors {
        match dr.tag {
            0x0a => setup_iso639_descriptor(es, dr),
            0x0E => {
                if let Some(btdr) = dvbpsi_decode_max_bitrate_dr(dr) {
                    if es.fmt.bitrate == 0 {
                        es.fmt.bitrate = btdr.max_bitrate.saturating_mul(50 * 8);
                    }
                }
            }
            _ => {}
        }
    }
}

// ============================================================================
// ISO 14496, Metadata (ID3), AVC, JPEG-2000, TTML Descriptors
// ============================================================================

pub fn setup_iso14496_descriptors(
    pes: &mut TsStream,
    pmt: Option<&TsPmt>,
    dvbpsies: &DvbpsiPmtEs,
) {
    for dr in &dvbpsies.descriptors {
        let mut len = dr.data.len();
        match dr.tag {
            0x1f => {
                while len >= 2 && pes.es.sl_es_id == 0 {
                    pes.es.sl_es_id = u16::from_be_bytes([dr.data[0], dr.data[1]]);
                    if len == 2 {
                        break;
                    }
                    len = len.saturating_sub(3);
                }
            }
            0x1e => {
                if len == 2 {
                    pes.es.sl_es_id = u16::from_be_bytes([dr.data[0], dr.data[1]]);
                    if dvbpsies.stream_type == 0x12 {
                        if pes.processor == StreamProcessorKind::None {
                            pes.processor = StreamProcessorKind::Sl;
                        }
                    } else if dvbpsies.stream_type == 0x13 {
                        pes.sections.push(SectionHandlerEntry {
                            table_id: 0x05,
                            table_id_ext: 0x00,
                            kind: SectionHandlerKind::SlPackets,
                        });
                    }
                    pes.always_receive = true;
                }
            }
            _ => {}
        }
    }

    if pes.es.sl_es_id != 0 {
        if let Some(pmt_ref) = pmt {
            if let Some(mpeg4_desc) = pmt_ref
                .mpeg4_descs
                .iter()
                .find(|d| d.es_id == pes.es.sl_es_id && d.ok)
            {
                setup_iso14496_logical_stream(&mpeg4_desc.dec_descr, &mut pes.es.fmt);
            }
        }
    }
}

fn setup_iso14496_logical_stream(dec: &Mpeg4DecoderDescriptor, fmt: &mut EsFormat) -> bool {
    match dec.stream_type {
        0x04 => match dec.object_type_indication {
            0x20 => fmt.change(EsCategory::Video, VLC_CODEC_MP4V),
            0x21 => fmt.change(EsCategory::Video, VLC_CODEC_H264),
            0x60..=0x65 | 0x6A => fmt.change(EsCategory::Video, VLC_CODEC_MPGV),
            _ => return false,
        },
        0x05 => match dec.object_type_indication {
            0x40 | 0x66 | 0x67 | 0x68 => fmt.change(EsCategory::Audio, VLC_CODEC_MP4A),
            0x69 | 0x6B => fmt.change(EsCategory::Audio, VLC_CODEC_MPGA),
            _ => return false,
        },
        _ => return false,
    }
    if !dec.dsi.is_empty() && fmt.extra.is_empty() {
        fmt.extra = dec.dsi.clone();
    }
    true
}

pub fn setup_metadata_descriptors(stream: &mut TsStream, dvbpsies: &DvbpsiPmtEs) {
    for dr in dvbpsies.descriptors.iter().filter(|d| d.tag == 0x26) {
        if dr.data.len() < 5 {
            continue;
        }
        let mut rest = dr.data.as_slice();
        if u16::from_be_bytes([rest[0], rest[1]]) == 0xFFFF {
            if rest.len() < 9 {
                return;
            }
            stream.es.metadata.application_format_identifier =
                VlcFourcc::from_bytes([rest[2], rest[3], rest[4], rest[5]]);
            rest = &rest[4..];
        }
        rest = &rest[2..];

        if rest.is_empty() {
            return;
        }
        if rest[0] == 0xFF {
            if rest.len() < 7 {
                return;
            }
            stream.es.metadata.format_identifier =
                VlcFourcc::from_bytes([rest[1], rest[2], rest[3], rest[4]]);
            rest = &rest[4..];
        }
        if rest.len() < 3 {
            return;
        }
        rest = &rest[1..];

        stream.es.metadata.service_id = rest[0];
        let flags = rest[1];

        if stream.es.metadata.application_format_identifier == METADATA_IDENTIFIER_ID3
            && stream.es.metadata.format_identifier == METADATA_IDENTIFIER_ID3
            && (flags & 0xF0) == 0x00
        {
            if stream.processor == StreamProcessorKind::None {
                stream.processor = StreamProcessorKind::MetadataId3;
            }
            break;
        }
    }
}

pub fn setup_avc_descriptors(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    if let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x28) {
        if dr.data.len() >= 4 {
            es.fmt.profile = i32::from(dr.data[0]);
            es.fmt.level = i32::from(dr.data[2]);
        }
    }
}

fn j2k_fill_color_profile(
    spec: u8,
) -> (VideoColorPrimaries, VideoTransferFunc, VideoColorSpace) {
    match spec {
        1 => (
            VideoColorPrimaries::Srgb,
            VideoTransferFunc::Srgb,
            VideoColorSpace::Srgb,
        ),
        2 => (
            VideoColorPrimaries::Bt601_625,
            VideoTransferFunc::Smpte170,
            VideoColorSpace::Bt601,
        ),
        3 => (
            VideoColorPrimaries::Bt709,
            VideoTransferFunc::Bt709,
            VideoColorSpace::Bt709,
        ),
        6 => (
            VideoColorPrimaries::Bt2020,
            VideoTransferFunc::Bt2020,
            VideoColorSpace::Bt2020,
        ),
        7 => (
            VideoColorPrimaries::Bt2020,
            VideoTransferFunc::SmpteSt2084,
            VideoColorSpace::Bt2020,
        ),
        _ => (
            VideoColorPrimaries::Undef,
            VideoTransferFunc::Undef,
            VideoColorSpace::Undef,
        ),
    }
}

pub fn setup_j2k_descriptors(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x32) else {
        return;
    };
    if dr.data.len() < 24 {
        return;
    }
    let d = &dr.data;
    es.fmt.change(EsCategory::Video, VLC_CODEC_JPEG2000);
    es.fmt.profile = i32::from(d[0]);
    es.fmt.level = i32::from(d[1]);
    es.fmt.video.width = u32::from_be_bytes([d[2], d[3], d[4], d[5]]);
    es.fmt.video.height = u32::from_be_bytes([d[6], d[7], d[8], d[9]]);
    es.fmt.video.frame_rate_base = u32::from(u16::from_be_bytes([d[18], d[19]]));
    es.fmt.video.frame_rate = u32::from(u16::from_be_bytes([d[20], d[21]]));
    let (primaries, transfer, space) = j2k_fill_color_profile(d[21]);
    es.fmt.video.primaries = primaries;
    es.fmt.video.transfer = transfer;
    es.fmt.video.space = space;
    es.interlaced = (d[23] & 0x40) != 0;
    if d.len() > 24 {
        es.fmt.extra = d[24..].to_vec();
    }
}

pub fn setup_ttml_extended_descriptor(dr: &DvbpsiDescriptor, fmt: &mut EsFormat) {
    const SUBTITLE_PURPOSE: [(u8, &str); 8] = [
        (0x00, DESC_SUBS_SAME_LANG),
        (0x01, DESC_SUBS_FOREIGN_LANG),
        (0x02, DESC_SUBS_ALL_LANG),
        (0x10, DESC_SUBS_HEARING_IMPAIRED),
        (0x11, DESC_SUBS_HEARING_IMPAIRED),
        (0x12, DESC_SUBS_HEARING_IMPAIRED),
        (0x30, DESC_SUBS_AUDIO_DESCRIPTION_TRANS),
        (0x31, DESC_SUBS_COMMENTARY),
    ];

    if dr.data.len() < 9 {
        return;
    }

    if fmt.language.is_none() {
        fmt.language = Some(String::from_utf8_lossy(&dr.data[1..4]).into_owned());
    }

    let mut rest = &dr.data[6..];
    let profiles_count = (dr.data[5] & 0x0F) as usize;
    let mut parsed_ok = rest.len() > profiles_count;
    if parsed_ok {
        rest = &rest[profiles_count..];

        if (dr.data[5] & 0x40) != 0 {
            if rest.len() <= 4 {
                parsed_ok = false;
            } else {
                rest = &rest[4..];
            }
        }
    }
    if parsed_ok && (dr.data[5] & 0x80) != 0 {
        let skip = 1usize + rest.first().copied().unwrap_or(0) as usize;
        if rest.len() <= 1 || rest.len() <= skip {
            parsed_ok = false;
        } else {
            rest = &rest[skip..];
        }
    }
    if parsed_ok {
        let text_len = rest.first().copied().unwrap_or(0) as usize;
        if text_len > 0 && rest.len() >= 1 + text_len && fmt.description.is_none() {
            fmt.description =
                Some(String::from_utf8_lossy(&rest[1..1 + text_len]).into_owned());
        }
    }

    let purpose_val = dr.data[4] >> 2;
    for &(val, desc) in &SUBTITLE_PURPOSE {
        if val == purpose_val {
            if fmt.description.is_none() {
                fmt.description = Some(desc.to_string());
            }
            break;
        }
    }
}

// ============================================================================
// Teletext & DVB Subtitling ES Setup
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct TsTeletextPage {
    teletext_type: u8,
    magazine: i32,
    page: i32,
    iso639: [u8; 3],
}

pub fn pmt_setup_es_teletext(split_es: bool, pes: &mut TsStream, dvbpsies: &DvbpsiPmtEs) {
    let mut pages: Vec<TsTeletextPage> = Vec::new();
    const MAX_TELETEXT_PAGES: usize = 2 * 64 + 20;

    for tag in [0x46u8, 0x56u8] {
        if let Some(dr) = pmt_es_find_descriptor(dvbpsies, tag) {
            if let Some(sub) = dvbpsi_decode_teletext_dr(dr) {
                for src in sub.pages {
                    if src.teletext_type >= 0x06 || pages.len() >= MAX_TELETEXT_PAGES {
                        continue;
                    }
                    pages.push(TsTeletextPage {
                        teletext_type: src.teletext_type,
                        magazine: if src.teletext_magazine_number != 0 {
                            i32::from(src.teletext_magazine_number)
                        } else {
                            8
                        },
                        page: i32::from(src.teletext_page_number),
                        iso639: src.iso6392_language_code,
                    });
                }
            }
        }
    }

    if let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x59) {
        if let Some(sub) = dvbpsi_decode_subtitling_dr(dr) {
            for src in sub.subtitles {
                if src.subtitling_type < 0x01
                    || src.subtitling_type > 0x03
                    || pages.len() >= MAX_TELETEXT_PAGES
                {
                    continue;
                }
                let ttype = if src.subtitling_type == 0x01 {
                    0x02
                } else {
                    0x03
                };
                let mag = (src.composition_page_id >> 8) as i32;
                pages.push(TsTeletextPage {
                    teletext_type: ttype,
                    magazine: if mag != 0 { mag } else { 8 },
                    page: i32::from(src.composition_page_id & 0xFF),
                    iso639: src.iso6392_language_code,
                });
            }
        }
    }

    pes.es.fmt.change(EsCategory::Spu, VLC_CODEC_TELETEXT);

    if !split_es || pages.is_empty() {
        pes.es.fmt.subs.teletext.magazine = 255;
        pes.es.fmt.subs.teletext.page = 0;
        pes.es.fmt.description = Some(TELETEXT_TYPES[1].to_string());

        let dr = pmt_es_find_descriptor(dvbpsies, 0x46)
            .or_else(|| pmt_es_find_descriptor(dvbpsies, 0x56));
        if !split_es {
            if let Some(desc) = dr {
                if !desc.data.is_empty() {
                    pes.es.fmt.extra = desc.data.clone();
                }
            }
        }
    } else {
        #[derive(Copy, Clone, Eq, PartialEq)]
        enum TxtPass {
            Subtitles,
            IndexPage,
            Other,
        }

        let base_fmt = pes.es.fmt.clone();
        let prog_num = pes.es.program_number;
        let mut use_primary = true;

        for pass in [TxtPass::Subtitles, TxtPass::IndexPage, TxtPass::Other] {
            for p in &pages {
                let matches_pass = match p.teletext_type {
                    0x01 => pass == TxtPass::IndexPage,
                    0x02 | 0x05 => pass == TxtPass::Subtitles,
                    _ => pass == TxtPass::Other,
                };
                if !matches_pass {
                    continue;
                }

                let priority = if pass == TxtPass::Subtitles {
                    ES_PRIORITY_SELECTABLE_MIN
                } else {
                    ES_PRIORITY_NOT_DEFAULTABLE
                };
                let language = Some(String::from_utf8_lossy(&p.iso639).into_owned());
                let description = TELETEXT_TYPES
                    .get(p.teletext_type as usize)
                    .map(|s| (*s).to_string());

                if use_primary {
                    pes.es.fmt.priority = priority;
                    pes.es.fmt.language = language;
                    pes.es.fmt.description = description;
                    pes.es.fmt.subs.teletext.magazine = p.magazine;
                    pes.es.fmt.subs.teletext.page = p.page;
                    use_primary = false;
                } else {
                    let mut extra_es = TsEs::new(prog_num);
                    extra_es.fmt = base_fmt.clone();
                    extra_es.fmt.priority = priority;
                    extra_es.fmt.language = language;
                    extra_es.fmt.description = description;
                    extra_es.fmt.subs.teletext.magazine = p.magazine;
                    extra_es.fmt.subs.teletext.page = p.page;
                    pes.add_extra_es(extra_es, true);
                }
            }
        }
    }
}

pub fn pmt_setup_es_dvb_subtitle(split_es: bool, pes: &mut TsStream, dvbpsies: &DvbpsiPmtEs) {
    pes.es.fmt.change(EsCategory::Spu, VLC_CODEC_DVBS);

    let dr = pmt_es_find_descriptor(dvbpsies, 0x59);
    let sub = dr.and_then(dvbpsi_decode_subtitling_dr);
    let page_count = sub
        .as_ref()
        .map(|s| {
            s.subtitles
                .iter()
                .filter(|item| {
                    matches!(item.subtitling_type, 0x10..=0x14 | 0x20..=0x24)
                })
                .count()
        })
        .unwrap_or(0);

    if !split_es || page_count == 0 {
        pes.es.fmt.subs.dvb.id = -1;
        pes.es.fmt.description = Some("DVB subtitles".to_string());
        if !split_es {
            if let Some(desc) = dr {
                if !desc.data.is_empty() {
                    pes.es.fmt.extra = desc.data.clone();
                }
            }
        }
    } else if let Some(sub_dr) = sub {
        let base_fmt = pes.es.fmt.clone();
        let prog_num = pes.es.program_number;

        for (i, p) in sub_dr.subtitles.iter().enumerate() {
            let language = Some(String::from_utf8_lossy(&p.iso6392_language_code).into_owned());
            let description = match p.subtitling_type {
                0x10..=0x14 => Some("DVB subtitles".to_string()),
                0x20..=0x24 => Some("DVB subtitles: hearing impaired".to_string()),
                _ => None,
            };
            let dvb_id = i32::from(p.composition_page_id)
                | (i32::from(p.ancillary_page_id) << 16);

            if i == 0 {
                pes.es.fmt.language = language;
                pes.es.fmt.description = description;
                pes.es.fmt.subs.dvb.id = dvb_id;
            } else {
                let mut extra_es = TsEs::new(prog_num);
                extra_es.fmt = base_fmt.clone();
                extra_es.fmt.language = language;
                extra_es.fmt.description = description;
                extra_es.fmt.subs.dvb.id = dvb_id;
                pes.add_extra_es(extra_es, true);
            }
        }
    }
}

// ============================================================================
// Opus Descriptor Setup & BitReader (`OpusSetup`)
// ============================================================================

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_offset: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_offset: 0,
        }
    }

    fn bits_left(&self) -> usize {
        if self.byte_pos >= self.data.len() {
            0
        } else {
            (self.data.len() - self.byte_pos) * 8 - usize::from(self.bit_offset)
        }
    }

    fn read_bits(&mut self, count: usize) -> Option<u32> {
        if count == 0 {
            return Some(0);
        }
        if count > 32 || self.bits_left() < count {
            return None;
        }
        let mut val: u32 = 0;
        for _ in 0..count {
            let bit = (self.data[self.byte_pos] >> (7 - self.bit_offset)) & 1;
            val = (val << 1) | u32::from(bit);
            self.bit_offset += 1;
            if self.bit_offset == 8 {
                self.bit_offset = 0;
                self.byte_pos += 1;
            }
        }
        Some(val)
    }
}

#[inline]
fn bit_width(v: u32) -> usize {
    (32 - v.leading_zeros()) as usize
}

pub fn opus_setup(data: &[u8], fmt: &mut EsFormat) -> VlcResult<()> {
    if data.len() < 2 {
        return Err(VlcError::InvalidArg("Opus descriptor too short".into()));
    }

    let mut stream_map = [0u8; 255];
    for (idx, slot) in stream_map.iter_mut().take(8).enumerate() {
        *slot = idx as u8;
    }

    let ccc = data[1];
    let channels: usize;
    let mapping: u8;
    let csc: usize;

    if ccc <= 8 {
        if ccc == 0 {
            mapping = 255;
            channels = 2;
        } else {
            channels = usize::from(ccc);
            mapping = if channels > 2 { 1 } else { 0 };
        }
        const P_CSC: [usize; 8] = [0, 1, 1, 2, 2, 2, 3, 3];
        csc = P_CSC[channels - 1];

        const MAPS: [[u8; 7]; 6] = [
            [2, 1, 0, 0, 0, 0, 0],
            [1, 2, 3, 0, 0, 0, 0],
            [4, 1, 2, 3, 0, 0, 0],
            [4, 1, 2, 3, 5, 0, 0],
            [4, 1, 2, 3, 5, 6, 0],
            [6, 1, 2, 3, 4, 5, 7],
        ];
        if channels > 2 {
            let count = channels - 1;
            stream_map[1..1 + count].copy_from_slice(&MAPS[channels - 3][..count]);
        }
    } else if ccc == 0x81 {
        if data.len() < 4 {
            return Err(VlcError::InvalidArg("Opus descriptor too short".into()));
        }
        channels = usize::from(data[2]);
        mapping = data[3];
        let mut parsed_csc = 0usize;
        if mapping != 0 {
            let mut br = BitReader::new(&data[4..]);
            let mut stream_count: usize = 1;
            if channels > 0 {
                let bits = bit_width((channels - 1) as u32);
                let sc = br
                    .read_bits(bits)
                    .ok_or_else(|| VlcError::InvalidArg("Opus descriptor too short".into()))?;
                stream_count = (sc as usize) + 1;
                let csc_bits = bit_width(stream_count as u32);
                parsed_csc = br
                    .read_bits(csc_bits)
                    .ok_or_else(|| VlcError::InvalidArg("Opus descriptor too short".into()))?
                    as usize;
            }
            let channel_bits = bit_width((stream_count + parsed_csc) as u32);
            if br.bits_left() < channels * channel_bits {
                return Err(VlcError::InvalidArg("Opus descriptor too short".into()));
            }
            let total_bits = stream_count + parsed_csc + 1;
            let silence_mask = if total_bits < 32 {
                ((1u32 << total_bits) - 1) as u8
            } else {
                0xFFu8
            };
            for slot in stream_map.iter_mut().take(channels) {
                let mut m = br
                    .read_bits(channel_bits)
                    .ok_or_else(|| VlcError::InvalidArg("Opus descriptor too short".into()))?
                    as u8;
                if m == silence_mask {
                    m = 0xFF;
                }
                *slot = m;
            }
        }
        csc = parsed_csc;
    } else if (0x80..=0x88).contains(&ccc) {
        let ch = usize::from(ccc - 0x80);
        if ch == 0 {
            mapping = 255;
            channels = 2;
        } else {
            channels = ch;
            mapping = 1;
        }
        csc = 0;
    } else {
        return Err(VlcError::Unsupported(format!(
            "Opus channel configuration 0x{ccc:02x} is reserved"
        )));
    }

    if channels == 0 {
        return Err(VlcError::Unsupported(format!(
            "Opus channel configuration 0x{:02x} not supported yet",
            data[1]
        )));
    }

    let nb_streams = channels.saturating_sub(csc) as u8;
    let nb_coupled = csc as u8;

    let mut opus_head = Vec::with_capacity(if mapping == 0 { 19 } else { 21 + channels });
    opus_head.extend_from_slice(b"OpusHead");
    opus_head.push(1); // version
    opus_head.push(channels as u8);
    opus_head.extend_from_slice(&0u16.to_le_bytes()); // preskip = 0
    opus_head.extend_from_slice(&48_000u32.to_le_bytes()); // input_sample_rate
    opus_head.extend_from_slice(&0i16.to_le_bytes()); // gain = 0
    opus_head.push(mapping);
    if mapping != 0 {
        opus_head.push(nb_streams);
        opus_head.push(nb_coupled);
        opus_head.extend_from_slice(&stream_map[..channels]);
    }

    fmt.change(EsCategory::Audio, VLC_CODEC_OPUS);
    fmt.extra = opus_head;
    fmt.audio.channels = channels as u32;
    fmt.audio.rate = 48_000;
    Ok(())
}

// ============================================================================
// Stream-Type Specific Setup Helpers
// ============================================================================

pub fn pmt_setup_es_0x02(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    if let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x02) {
        if let Some(vdr) = dvbpsi_decode_vstream_dr(dr) {
            if vdr.frame_rate_code > 1 && vdr.frame_rate_code < 9 && !vdr.multiple_frame_rate {
                const CODE_TO_FRAME_RATE: [(u32, u32); 8] = [
                    (24000, 1001),
                    (24, 1),
                    (25, 1),
                    (30000, 1001),
                    (30, 1),
                    (50, 1),
                    (60000, 1001),
                    (60, 1),
                ];
                let (num, den) = CODE_TO_FRAME_RATE[(vdr.frame_rate_code - 1) as usize];
                es.fmt.video.frame_rate = num;
                es.fmt.video.frame_rate_base = den;
            }
            if !vdr.mpeg2 && es.fmt.codec == VLC_CODEC_MPGV {
                es.fmt.original_fourcc = VLC_CODEC_MP1V;
            }
        }
    }

    if let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0x34) {
        if !dr.data.is_empty() && (dr.data[0] & 0x80) != 0 {
            es.fmt.video.multiview_mode = match dr.data[0] & 0x7F {
                0x03 => VideoMultiviewMode::StereoSbs,
                0x04 => VideoMultiviewMode::StereoTb,
                _ => VideoMultiviewMode::Mode2D,
            };
        }
    }
}

pub fn pmt_setup_es_0x05_private_data(
    standard: TsStandard,
    dvbpsies: &DvbpsiPmtEs,
) -> Vec<(u16, u8)> {
    let mut apps = Vec::new();
    if standard == TsStandard::Dvb || standard == TsStandard::Auto {
        if let Some(ait_dr) = pmt_es_find_descriptor(dvbpsies, 0x6F) {
            for chunk in ait_dr.data.chunks_exact(3) {
                let app_type = ((u16::from(chunk[0] & 0x7F)) << 8) | u16::from(chunk[1]);
                let version = chunk[2] & 0x1F;
                apps.push((app_type, version));
            }
        }
    }
    apps
}

pub fn pmt_setup_es_0x06(demux: &TsDemuxState, pes: &mut TsStream, dvbpsies: &DvbpsiPmtEs) {
    let subs_dr_present = pmt_es_find_descriptor(dvbpsies, 0x59).is_some();

    if pmt_es_has_registration(dvbpsies, b"EAC3")
        || pmt_es_find_descriptor(dvbpsies, 0x7a).is_some()
    {
        pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_EAC3);
    } else if pmt_es_has_registration(dvbpsies, b"AC-3")
        || pmt_es_find_descriptor(dvbpsies, 0x6a).is_some()
        || pmt_es_find_descriptor(dvbpsies, 0x81).is_some()
    {
        pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_A52);
    } else if pmt_es_has_registration(dvbpsies, b"DTS1")
        || pmt_es_has_registration(dvbpsies, b"DTS2")
        || pmt_es_has_registration(dvbpsies, b"DTS3")
        || pmt_es_find_descriptor(dvbpsies, 0x73).is_some()
    {
        pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
    } else if pmt_es_has_registration(dvbpsies, b"BSSD") && !subs_dr_present {
        pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_302M);
        pes.es.fmt.packetized = true;
    } else if pmt_es_has_registration(dvbpsies, b"HEVC") {
        pes.es.fmt.change(EsCategory::Video, VLC_CODEC_HEVC);
    } else if let Some(desc) = pmt_es_find_descriptor(dvbpsies, 0x7f) {
        if desc.data.len() >= 2 {
            match desc.data[0] {
                0x80 => {
                    if pmt_es_has_registration(dvbpsies, b"Opus") {
                        let _ = opus_setup(&desc.data, &mut pes.es.fmt);
                    }
                }
                0x0E => {
                    pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
                    pes.es.fmt.profile = PROFILE_DTS_HD;
                }
                0x0F => {
                    pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
                }
                0x15 => {
                    pes.es.fmt.change(EsCategory::Audio, VLC_CODEC_AC4);
                }
                0x20 => {
                    pes.es.fmt.change(EsCategory::Spu, VLC_CODEC_TTML_TS);
                    setup_ttml_extended_descriptor(desc, &mut pes.es.fmt);
                }
                _ => {}
            }
        }
    } else if demux.standard == TsStandard::Arib {
        if let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0xFD) {
            if dr.data.len() >= 2 {
                let data_component_id = u16::from_be_bytes([dr.data[0], dr.data[1]]);
                if data_component_id == 0x0008
                    && pmt_es_has_component_tag_between(dvbpsies, 0x30, 0x37)
                {
                    pes.es.fmt.change(EsCategory::Spu, VLC_CODEC_ARIB_A);
                    pes.es.fmt.description = Some("ARIB subtitles".to_string());
                } else if data_component_id == 0x0012
                    && pmt_es_has_component_tag_between(dvbpsies, 0x87, 0x88)
                {
                    pes.es.fmt.change(EsCategory::Spu, VLC_CODEC_ARIB_C);
                    pes.es.fmt.description = Some("ARIB subtitles".to_string());
                }
            }
        }
    } else {
        if let Some(subs_dr) = pmt_es_find_descriptor(dvbpsies, 0x59) {
            if let Some(sub) = dvbpsi_decode_subtitling_dr(subs_dr) {
                for item in &sub.subtitles {
                    if pes.es.fmt.cat != EsCategory::Unknown {
                        break;
                    }
                    match item.subtitling_type {
                        0x01..=0x03 => pmt_setup_es_teletext(demux.split_es, pes, dvbpsies),
                        0x10..=0x14 | 0x20..=0x24 => {
                            pmt_setup_es_dvb_subtitle(demux.split_es, pes, dvbpsies);
                        }
                        _ => {}
                    }
                }
            }
        }

        if pes.es.fmt.cat == EsCategory::Unknown
            && (pmt_es_find_descriptor(dvbpsies, 0x45).is_some()
                || pmt_es_find_descriptor(dvbpsies, 0x46).is_some()
                || pmt_es_find_descriptor(dvbpsies, 0x56).is_some())
        {
            pmt_setup_es_teletext(demux.split_es, pes, dvbpsies);
        }
    }
}

pub fn pmt_setup_es_0x_ea(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    if !pmt_es_has_registration(dvbpsies, b"VC-1") {
        return;
    }
    es.fmt.change(EsCategory::Video, VLC_CODEC_VC1);
}

pub fn pmt_setup_es_0x_d1(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    if !pmt_es_has_registration(dvbpsies, b"drac") {
        return;
    }
    es.fmt.change(EsCategory::Video, VLC_CODEC_DIRAC);
}

pub fn pmt_setup_es_0x_a0(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) {
    let Some(dr) = pmt_es_find_descriptor(dvbpsies, 0xa0) else {
        return;
    };
    if dr.data.len() < 10 {
        return;
    }
    let d = &dr.data;
    es.fmt.change(
        EsCategory::Video,
        VlcFourcc::from_bytes([d[0], d[1], d[2], d[3]]),
    );
    es.fmt.video.width = u32::from(u16::from_be_bytes([d[4], d[5]]));
    es.fmt.video.height = u32::from(u16::from_be_bytes([d[6], d[7]]));
    es.fmt.video.visible_width = es.fmt.video.width;
    es.fmt.video.visible_height = es.fmt.video.height;
    let extra_len = usize::from(u16::from_be_bytes([d[8], d[9]]));
    if extra_len > 0 {
        let copy_len = extra_len.min(d.len() - 10);
        es.fmt.extra = d[10..10 + copy_len].to_vec();
    }
    es.fmt.packetized = true;
}

pub fn pmt_setup_es_0x83(pmt: &DvbpsiPmt, es: &mut TsEs, pid: u16) {
    if pmt.program_number == 0x1 && pmt.pcr_pid == 0x1000 && (pid >> 8) == 0x11 {
        es.fmt.change(EsCategory::Audio, VLC_CODEC_WIDI_LPCM);
    } else {
        es.fmt.change(EsCategory::Audio, VLC_CODEC_DVD_LPCM);
    }
}

pub fn pmt_setup_es_hdmv(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) -> bool {
    match dvbpsies.stream_type {
        0x80 => es.fmt.change(EsCategory::Audio, VLC_CODEC_BD_LPCM),
        0x81 => es.fmt.change(EsCategory::Audio, VLC_CODEC_A52),
        0x85 | 0x86 => {
            es.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
            es.fmt.profile = PROFILE_DTS_HD;
        }
        0x82 | 0xA2 => es.fmt.change(EsCategory::Audio, VLC_CODEC_DTS),
        0x83 => es.fmt.change(EsCategory::Audio, VLC_CODEC_TRUEHD),
        0x84 | 0xA1 => es.fmt.change(EsCategory::Audio, VLC_CODEC_EAC3),
        0x90 => es.fmt.change(EsCategory::Spu, VLC_CODEC_BD_PG),
        0x91 => es.fmt.change(EsCategory::Unknown, VlcFourcc(0)),
        0x92 => es.fmt.change(EsCategory::Spu, VLC_CODEC_BD_TEXT),
        0xEA => es.fmt.change(EsCategory::Video, VLC_CODEC_VC1),
        _ => return false,
    }
    true
}

pub fn pmt_setup_es_registration(es: &mut TsEs, dvbpsies: &DvbpsiPmtEs) -> bool {
    const REGS: [([u8; 4], EsCategory, VlcFourcc); 8] = [
        (*b"AC-3", EsCategory::Audio, VLC_CODEC_A52),
        (*b"EAC3", EsCategory::Audio, VLC_CODEC_EAC3),
        (*b"DTS1", EsCategory::Audio, VLC_CODEC_DTS),
        (*b"DTS2", EsCategory::Audio, VLC_CODEC_DTS),
        (*b"DTS3", EsCategory::Audio, VLC_CODEC_DTS),
        (*b"BSSD", EsCategory::Audio, VLC_CODEC_302M),
        (*b"VC-1", EsCategory::Video, VLC_CODEC_VC1),
        (*b"drac", EsCategory::Video, VLC_CODEC_DIRAC),
    ];

    for &(tag, cat, codec) in &REGS {
        if pmt_es_has_registration(dvbpsies, &tag) {
            es.fmt.change(cat, codec);
            if codec == VLC_CODEC_A52 && dvbpsies.stream_type == 0x87 {
                es.fmt.codec = VLC_CODEC_EAC3;
            }
            return true;
        }
    }
    false
}

pub fn pid_fill_format(
    pes: &mut TsStream,
    stream_type: u8,
    datatype: &mut TsTransportType,
) {
    let fmt = &mut pes.es.fmt;
    match stream_type {
        0x01 => {
            fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
            fmt.original_fourcc = VLC_CODEC_MP1V;
        }
        0x02 | 0x80 => fmt.change(EsCategory::Video, VLC_CODEC_MPGV),
        0x03 | 0x04 => fmt.change(EsCategory::Audio, VLC_CODEC_MPGA),
        0x0f => {
            fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
            fmt.original_fourcc = VlcFourcc::from_bytes(*b"ADTS");
        }
        0x10 => fmt.change(EsCategory::Video, VLC_CODEC_MP4V),
        0x11 => {
            fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
            fmt.original_fourcc = VlcFourcc::from_bytes(*b"HEAD");
        }
        0x1B => fmt.change(EsCategory::Video, VLC_CODEC_H264),
        0x1C => fmt.change(EsCategory::Audio, VLC_CODEC_MP4A),
        0x24 => fmt.change(EsCategory::Video, VLC_CODEC_HEVC),
        0x2D => fmt.change(EsCategory::Audio, VLC_CODEC_MPEGH),
        0x33 => fmt.change(EsCategory::Video, VLC_CODEC_VVC),
        0x42 => fmt.change(EsCategory::Video, VLC_CODEC_CAVS),
        0x81 => fmt.change(EsCategory::Audio, VLC_CODEC_A52),
        0x82 => {
            fmt.change(EsCategory::Spu, VLC_CODEC_SCTE_27);
            *datatype = TsTransportType::Sections;
            pes.sections.push(SectionHandlerEntry {
                table_id: 0xC6,
                table_id_ext: 0x00,
                kind: SectionHandlerKind::Scte27,
            });
        }
        0x84 => fmt.change(EsCategory::Audio, VLC_CODEC_SDDS),
        0x85 | 0x8a => fmt.change(EsCategory::Audio, VLC_CODEC_DTS),
        0x87 => fmt.change(EsCategory::Audio, VLC_CODEC_EAC3),
        0x91 => fmt.change(EsCategory::Audio, VlcFourcc::from_bytes(*b"a52b")),
        0x92 => fmt.change(EsCategory::Spu, VlcFourcc::from_bytes(*b"spub")),
        0x94 => fmt.change(EsCategory::Audio, VlcFourcc::from_bytes(*b"sddb")),
        _ => fmt.change(EsCategory::Unknown, VlcFourcc(0)),
    }
}

pub fn fill_pes_from_dvbpsi_es(
    demux: &TsDemuxState,
    dvbpsipmt: &DvbpsiPmt,
    dvbpsies: &DvbpsiPmtEs,
    registration_type: TsPmtRegistrationType,
    pmt: Option<&TsPmt>,
    pes: &mut TsStream,
) {
    let mut type_change = TsTransportType::Pes;
    pid_fill_format(pes, dvbpsies.stream_type, &mut type_change);
    pes.stream_type = dvbpsies.stream_type;

    let mut registration_applied = false;
    if dvbpsies.stream_type >= 0x80 {
        if registration_type == TsPmtRegistrationType::Bluray {
            registration_applied = pmt_setup_es_hdmv(&mut pes.es, dvbpsies);
        } else {
            registration_applied = pmt_setup_es_registration(&mut pes.es, dvbpsies);
        }
    }

    if !registration_applied {
        pes.transport = type_change;
        match dvbpsies.stream_type {
            0x02 => pmt_setup_es_0x02(&mut pes.es, dvbpsies),
            0x05 => {
                pes.transport = TsTransportType::Sections;
                let _ = pmt_setup_es_0x05_private_data(demux.standard, dvbpsies);
            }
            0x06 => pmt_setup_es_0x06(demux, pes, dvbpsies),
            0x0a..=0x0d => pes.transport = TsTransportType::Ignore,
            0x13 => {
                pes.transport = TsTransportType::Sections;
                setup_iso14496_descriptors(pes, pmt, dvbpsies);
            }
            0x0f..=0x12 => setup_iso14496_descriptors(pes, pmt, dvbpsies),
            0x15 => setup_metadata_descriptors(pes, dvbpsies),
            0x1b => setup_avc_descriptors(&mut pes.es, dvbpsies),
            0x21 => setup_j2k_descriptors(&mut pes.es, dvbpsies),
            0x83 => pmt_setup_es_0x83(dvbpsipmt, &mut pes.es, dvbpsies.pid),
            0xa0 => pmt_setup_es_0x_a0(&mut pes.es, dvbpsies),
            0xd1 => pmt_setup_es_0x_d1(&mut pes.es, dvbpsies),
            0xEA => pmt_setup_es_0x_ea(&mut pes.es, dvbpsies),
            _ => {}
        }
    }

    if pes.es.fmt.cat == EsCategory::Audio {
        setup_audio_extended_descriptors(demux.standard, &mut pes.es, dvbpsies);
    }

    setup_standard_es_descriptors(&mut pes.es, dvbpsies);

    if registration_type == TsPmtRegistrationType::Bluray {
        if dvbpsies.pid == 0x1015 && pmt_es_has_registration(dvbpsies, b"HDMV") {
            pes.es.fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
        } else if (0x1a00..=0x1a1f).contains(&dvbpsies.pid)
            || (0x1b00..=0x1b1f).contains(&dvbpsies.pid)
        {
            pes.es.fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
        } else {
            pes.es.fmt.priority =
                0xFFFF - i32::from(dvbpsies.pid) + ES_PRIORITY_SELECTABLE_MIN;
        }
    }

    pes.es.fmt.packetized = false;
    pes.es.fmt.group = i32::from(dvbpsipmt.program_number);
    pes.es.program_number = i32::from(dvbpsipmt.program_number);
    if demux.es_id_pid {
        pes.es.fmt.id = i32::from(dvbpsies.pid);
    }
}

// ============================================================================
// CA PMT & PMT Callback (`CreateCAPMTInfo`, `SendCAPMTUpdate`, `PMTCallBack`)
// ============================================================================

pub fn create_capmt_info(pmt: &DvbpsiPmt) -> En50221CapmtInfo {
    let mut info = En50221CapmtInfo::new(pmt.version, pmt.program_number);
    for dr in &pmt.descriptors {
        if dr.tag == 0x09 {
            info.add_ca_descriptor(&dr.data);
        }
    }
    for es in &pmt.es_list {
        let idx = info.add_es(es.stream_type, es.pid);
        for dr in &es.descriptors {
            if dr.tag == 0x09 {
                info.add_es_ca_descriptor(idx, &dr.data);
            }
        }
    }
    info
}

pub fn send_capmt_update(demux: &mut TsDemuxState, pmt_pid: u16) {
    let capmt = demux
        .peek_pid(pmt_pid)
        .and_then(|p| p.pmt.as_ref())
        .and_then(|pmt| pmt.ctx.capmt.clone());
    if let Some(info) = capmt {
        demux.sent_capmts.push(info);
    }
}

pub fn pmt_callback(demux: &mut TsDemuxState, pmt_table: &DvbpsiPmt) -> VlcResult<()> {
    demux.log_dbg(format!(
        "PMTCallBack called for program {}",
        pmt_table.program_number
    ));

    let pat_programs = {
        let pat_pid = demux
            .peek_pid(TS_PSI_PAT_PID)
            .ok_or_else(|| VlcError::InvalidArg("Missing PAT PID".into()))?;
        if pat_pid.pid_type != TsPidType::Pat {
            return Err(VlcError::InvalidArg("PID 0 is not PAT".into()));
        }
        pat_pid
            .pat
            .as_ref()
            .map(|p| p.programs.clone())
            .unwrap_or_default()
    };

    let mut found_pmt_pid: Option<u16> = None;
    for pmt_pid in pat_programs {
        if let Some(pid_entry) = demux.peek_pid(pmt_pid) {
            if pid_entry.pid_type == TsPidType::Pmt {
                if let Some(pmt) = pid_entry.pmt.as_ref() {
                    if pmt.number != TS_USER_PMT_NUMBER
                        && pmt.number == i32::from(pmt_table.program_number)
                    {
                        found_pmt_pid = Some(pmt_pid);
                        break;
                    }
                }
            }
        }
    }

    let Some(pmt_pid) = found_pmt_pid else {
        demux.log_dbg("unreferenced program (broken stream)");
        return Ok(());
    };

    demux.get_pid(pmt_pid).flags |= FLAG_SEEN;

    let (old_version, pmt_number) = {
        let pmt = demux
            .peek_pid(pmt_pid)
            .and_then(|p| p.pmt.as_ref())
            .ok_or_else(|| VlcError::InvalidArg("Missing PMT state".into()))?;
        (pmt.version, pmt.number)
    };

    if old_version != -1
        && (!pmt_table.current_next || old_version == i32::from(pmt_table.version))
    {
        return Ok(());
    }

    let mut pid_to_decref = Vec::new();
    let mut reg_type = TsPmtRegistrationType::None;
    let mut pmt_snapshot_for_es;

    {
        let standard = demux.standard;
        let pmt = demux
            .get_pid(pmt_pid)
            .pmt
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("Missing PMT state".into()))?;
        pid_to_decref.append(&mut pmt.e_streams);
        if let Some(base) = pmt.atsc_si_base_pid.take() {
            pid_to_decref.push(base);
        }
        if let Some(sdt) = pmt.si_sdt_pid.take() {
            pid_to_decref.push(sdt);
        }
        pmt.iod = None;
        pmt.pid_pcr = i32::from(pmt_table.pcr_pid);
        pmt.version = i32::from(pmt_table.version);

        parse_pmt_registrations(
            standard,
            &pmt_table.descriptors,
            pmt,
            &mut reg_type,
        );
        pmt_snapshot_for_es = pmt.clone();
    }

    demux.log_dbg(format!(
        "new PMT program number={} version={} pid_pcr={}",
        pmt_table.program_number, pmt_table.version, pmt_table.pcr_pid
    ));

    if demux.is_program_selected(pmt_number) {
        demux.set_pid_filter(pmt_table.pcr_pid, true);
    }

    if demux.standard == TsStandard::Auto {
        match reg_type {
            TsPmtRegistrationType::Bluray => demux.change_standard(TsStandard::Mpeg),
            TsPmtRegistrationType::Arib => demux.change_standard(TsStandard::Arib),
            TsPmtRegistrationType::Atsc => demux.change_standard(TsStandard::Atsc),
            TsPmtRegistrationType::None => {
                if demux.peek_pid(ATSC_BASE_PID).is_some_and(|p| p.seen()) {
                    demux.change_standard(TsStandard::Atsc);
                } else {
                    demux.standard = probe_pmt_standard(pmt_table);
                }
            }
        }
    }

    let priv_notes = parse_pmt_private_registrations(&pmt_table.descriptors, demux.standard);
    for note in priv_notes {
        demux.log_dbg(format!(" * PMT descriptor: {note}"));
    }

    let mut has_encryption = false;

    for dvbpsies in &pmt_table.es_list {
        let existing_type = demux
            .peek_pid(dvbpsies.pid)
            .map(|p| p.pid_type)
            .unwrap_or(TsPidType::Free);
        if existing_type != TsPidType::Stream && existing_type != TsPidType::Free {
            demux.log_dbg(format!(
                " * PMT wants to create PES on pid {} used by non PES",
                dvbpsies.pid
            ));
            continue;
        }

        let type_desc = iso13818_1_get_stream_type_description(dvbpsies.stream_type);
        demux.log_dbg(format!(
            "  * pid={} type=0x{:x} {}",
            dvbpsies.pid, dvbpsies.stream_type, type_desc
        ));

        for dr in &dvbpsies.descriptors {
            if dr.tag == 0x09 {
                has_encryption = true;
            }
        }

        let pid_in_use = existing_type == TsPidType::Stream;
        if !demux.pid_setup(TsPidType::Stream, dvbpsies.pid) {
            continue;
        }

        if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
            pmt.e_streams.push(dvbpsies.pid);
        }
        let pid_seen_mask = demux.get_pid(dvbpsies.pid).flags & FLAG_SEEN;
        demux.get_pid(dvbpsies.pid).flags |= pid_seen_mask;

        let mut temp_pes = TsStream::new(pmt_number);
        fill_pes_from_dvbpsi_es(
            demux,
            pmt_table,
            dvbpsies,
            reg_type,
            Some(&pmt_snapshot_for_es),
            &mut temp_pes,
        );

        if temp_pes.es.fmt.cat == EsCategory::Unknown && temp_pes.es.fmt.description.is_none() {
            temp_pes.es.fmt.description = Some(type_desc.to_string());
        }

        let create_es = temp_pes.es.fmt.cat != EsCategory::Unknown;

        if pid_in_use {
            let can_reuse = demux
                .peek_pid(dvbpsies.pid)
                .and_then(|p| p.stream.as_ref())
                .and_then(|s| s.find_es(pmt_number))
                .is_some_and(|existing_es| {
                    let ofmt = &existing_es.fmt;
                    let nfmt = &temp_pes.es.fmt;
                    ofmt.is_similar(nfmt)
                        && ofmt.extra == nfmt.extra
                        && ofmt.language == nfmt.language
                        && temp_pes.es.count_extra() == existing_es.count_extra()
                });

            if !can_reuse {
                if let Some(stream) = demux.get_pid(dvbpsies.pid).stream.as_mut() {
                    if stream.es.program_number == pmt_number {
                        stream.es = temp_pes.es;
                    } else if let Some(slot) = stream.find_es_mut(pmt_number) {
                        *slot = temp_pes.es;
                    } else {
                        stream.add_extra_es(temp_pes.es, false);
                    }
                }
            }
        } else {
            demux.get_pid(dvbpsies.pid).stream = Some(temp_pes);
        }

        if create_es {
            demux.pmt_es_count += 1;
        }
    }

    if demux.standard == TsStandard::Arib && has_encryption {
        demux.aribcam_attached = true;
    }

    if demux.standard == TsStandard::Atsc {
        if demux.pid_setup(TsPidType::Psip, ATSC_BASE_PID) {
            if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
                pmt.atsc_si_base_pid = Some(ATSC_BASE_PID);
            }
            demux.set_pid_filter(ATSC_BASE_PID, true);
        }
    } else if demux.standard != TsStandard::Mpeg
        && demux.standard != TsStandard::Tdmb
        && demux.pid_setup(TsPidType::Si, TS_SI_SDT_PID)
    {
        if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
            pmt.si_sdt_pid = Some(TS_SI_SDT_PID);
        }
        demux.set_pid_filter(TS_SI_SDT_PID, true);
    }

    for pid in pid_to_decref {
        demux.pid_release(pid);
    }

    let capmt_info = create_capmt_info(pmt_table);
    let trust_pcr = demux.trust_pcr;
    if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
        pmt.ctx.capmt = Some(capmt_info);
        if !trust_pcr {
            let cand = pmt.e_streams.first().copied().map(i32::from).unwrap_or(-1);
            pmt.pid_pcr = cand;
            pmt.pcr.disable = true;
        }
        pmt_snapshot_for_es = pmt.clone();
        let _ = pmt_snapshot_for_es;
    }

    Ok(())
}

// ============================================================================
// Manual User PMT Parser (`UserPmt`)
// ============================================================================

fn parse_c_ulong_prefix(input: &str) -> Option<(u64, &str)> {
    let trimmed = input.trim_start();
    let (radix, digits_str) = if let Some(rest) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        (16, rest)
    } else if trimmed.starts_with('0')
        && trimmed.as_bytes().get(1).is_some_and(|b| b.is_ascii_digit())
    {
        (8, &trimmed[1..])
    } else {
        (10, trimmed)
    };

    let end = digits_str
        .char_indices()
        .take_while(|&(_, c)| c.is_digit(radix))
        .last()
        .map(|(idx, c)| idx + c.len_utf8())?;

    let val = u64::from_str_radix(&digits_str[..end], radix).ok()?;
    Some((val, &digits_str[end..]))
}

/// Parses a VLC `--ts-user-pmt` specification string such as
/// `"100:1=101:video=mpgv,102:audio=mpga,101:pcr"` and configures the demux state.
pub fn user_pmt(demux: &mut TsDemuxState, fmt_spec: &str) -> VlcResult<()> {
    let (pid_val, mut rest) = parse_c_ulong_prefix(fmt_spec)
        .ok_or_else(|| VlcError::InvalidArg("Invalid user PMT PID".into()))?;
    if !(2..8192).contains(&pid_val) {
        return Err(VlcError::InvalidArg(format!(
            "User PMT PID {pid_val} out of range"
        )));
    }
    let pmt_pid = pid_val as u16;

    let mut number: i32 = 0;
    if let Some(after_colon) = rest.strip_prefix(':') {
        if let Some((num_val, rem)) = parse_c_ulong_prefix(after_colon) {
            number = num_val as i32;
            rest = rem;
        }
    }

    if !demux.pid_setup(TsPidType::Pmt, pmt_pid) {
        return Err(VlcError::Generic("Failed to setup user PMT PID".into()));
    }

    let effective_number = if number != 0 {
        number
    } else {
        TS_USER_PMT_NUMBER
    };
    let attach_prog = if effective_number != TS_USER_PMT_NUMBER {
        effective_number as u16
    } else {
        1
    };

    if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
        pmt.number = effective_number;
        pmt.ctx.decoder_role = Some(PsiDecoderRole::Pmt(attach_prog));
    }

    if let Some(pat) = demux.get_pid(TS_PSI_PAT_PID).pat.as_mut() {
        pat.programs.push(pmt_pid);
    }
    demux.programs.push(i32::from(pmt_pid));
    demux.default_selection = true;

    if let Some(eq_idx) = rest.find('=') {
        let es_list_str = &rest[eq_idx + 1..];
        for item in es_list_str.split(',') {
            if item.is_empty() {
                continue;
            }
            let Some((es_pid_val, es_rest)) = parse_c_ulong_prefix(item) else {
                continue;
            };
            let Some(opt_str) = es_rest.strip_prefix(':') else {
                continue;
            };
            if !(2..8192).contains(&es_pid_val) {
                continue;
            }
            let es_pid = es_pid_val as u16;

            if opt_str == "pcr" {
                if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
                    pmt.pid_pcr = i32::from(es_pid);
                }
                continue;
            }

            let is_free = demux
                .peek_pid(es_pid)
                .is_none_or(|p| p.pid_type == TsPidType::Free);
            if !is_free {
                continue;
            }

            let (opt, arg) = match opt_str.split_once('=') {
                Some((o, a)) => (o, Some(a)),
                None => (opt_str, None),
            };

            if !demux.pid_setup(TsPidType::Stream, es_pid) {
                continue;
            }

            if let Some(pmt) = demux.get_pid(pmt_pid).pmt.as_mut() {
                pmt.e_streams.push(es_pid);
                if pmt.pid_pcr <= 0 {
                    pmt.pid_pcr = i32::from(es_pid);
                }
            }

            let mut stream = TsStream::new(number);
            if let Some(fourcc_str) = arg.filter(|s| s.len() == 4) {
                let bytes = fourcc_str.as_bytes();
                let codec = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                let cat = match opt {
                    "video" => EsCategory::Video,
                    "audio" => EsCategory::Audio,
                    "spu" => EsCategory::Spu,
                    _ => EsCategory::Unknown,
                };
                stream.es.fmt.change(cat, codec);
                stream.es.fmt.packetized = false;
            } else if let Some((stype, _)) = parse_c_ulong_prefix(opt) {
                let mut transport = stream.transport;
                pid_fill_format(&mut stream, stype as u8, &mut transport);
                stream.transport = transport;
            }

            stream.es.fmt.group = number;
            if demux.es_id_pid {
                stream.es.fmt.id = i32::from(es_pid);
            }
            if stream.es.fmt.cat != EsCategory::Unknown {
                demux.pmt_es_count += 1;
            }
            demux.get_pid(es_pid).stream = Some(stream);
        }
    }

    demux.user_pmt = true;
    Ok(())
}

// ============================================================================
// PSI PAT Attach & TS Packet Push Entrypoints
// ============================================================================

pub fn ts_psi_pat_attach(pat_pid: &mut TsPid) -> bool {
    if pat_pid.pid_type != TsPidType::Pat || pat_pid.pid != TS_PSI_PAT_PID {
        return false;
    }
    if let Some(pat) = pat_pid.pat.as_mut() {
        pat.ctx.decoder_role = Some(PsiDecoderRole::Pat);
        true
    } else {
        false
    }
}

/// Pushes a raw 188-byte MPEG-TS packet onto a PAT or PMT PID context, assembling
/// PSI sections when a payload unit start indicator (PUSI) is present.
pub fn ts_psi_packet_push(pid: &mut TsPid, pkt: &[u8]) -> Option<Vec<u8>> {
    if pkt.len() < 4 || pkt[0] != 0x47 {
        return None;
    }
    let adaptation_control = (pkt[3] >> 4) & 0x03;
    if adaptation_control == 0 || adaptation_control == 2 {
        return None;
    }
    let mut payload_offset = 4usize;
    if adaptation_control == 3 {
        let adapt_len = usize::from(*pkt.get(4)?);
        payload_offset = 5 + adapt_len;
    }
    if payload_offset >= pkt.len() {
        return None;
    }
    let pusi = (pkt[1] & 0x40) != 0;

    let ctx = match pid.pid_type {
        TsPidType::Pat => pid.pat.as_mut().map(|p| &mut p.ctx),
        TsPidType::Pmt => pid.pmt.as_mut().map(|p| &mut p.ctx),
        _ => None,
    }?;

    if pusi {
        let pointer = usize::from(pkt[payload_offset]);
        let start = payload_offset + 1 + pointer;
        if start >= pkt.len() {
            return None;
        }
        ctx.section_buffer.clear();
        ctx.section_buffer.extend_from_slice(&pkt[start..]);
    } else if !ctx.section_buffer.is_empty() {
        ctx.section_buffer.extend_from_slice(&pkt[payload_offset..]);
    }

    if ctx.section_buffer.len() >= 3 {
        let sec_len =
            usize::from(u16::from_be_bytes([ctx.section_buffer[1], ctx.section_buffer[2]]) & 0x0FFF);
        let total_len = 3 + sec_len;
        if ctx.section_buffer.len() >= total_len {
            let complete = ctx.section_buffer[..total_len].to_vec();
            ctx.section_buffer.clear();
            return Some(complete);
        }
    }
    None
}

impl fmt::Display for TsPmtRegistrationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::None => "NONE",
            Self::Bluray => "BLURAY",
            Self::Atsc => "ATSC",
            Self::Arib => "ARIB",
        };
        f.write_str(name)
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pat_check_and_pat_callback_select_program() {
        let mut demux = TsDemuxState::default();
        assert!(ts_psi_pat_attach(demux.get_pid(TS_PSI_PAT_PID)));

        let bad_pat = DvbpsiPat {
            ts_id: 1,
            version: 1,
            current_next: true,
            programs: vec![
                DvbpsiPatProgram { number: 1, pid: 100 },
                DvbpsiPatProgram { number: 2, pid: 100 },
            ],
        };
        assert!(pat_check(&bad_pat).is_err());

        let good_pat = DvbpsiPat {
            ts_id: 0x0042,
            version: 3,
            current_next: true,
            programs: vec![
                DvbpsiPatProgram { number: 0, pid: 16 },
                DvbpsiPatProgram {
                    number: 101,
                    pid: 0x0100,
                },
            ],
        };
        pat_callback(&mut demux, &good_pat).expect("valid PAT should succeed");

        let pat_pid = demux.peek_pid(TS_PSI_PAT_PID).unwrap();
        assert!(pat_pid.seen());
        let pat = pat_pid.pat.as_ref().unwrap();
        assert_eq!(pat.version, 3);
        assert_eq!(pat.ts_id, 0x0042);
        assert_eq!(pat.programs, vec![0x0100]);
        assert_eq!(demux.programs, vec![101]);
        assert_eq!(demux.es_creation, TsEsCreation::CreateEs);
        let pmt_pid = demux.peek_pid(0x0100).unwrap();
        assert_eq!(pmt_pid.pid_type, TsPidType::Pmt);
        assert_eq!(pmt_pid.pmt.as_ref().unwrap().number, 101);
    }

    #[test]
    fn pmt_callback_and_descriptor_mapping() {
        let mut demux = TsDemuxState::default();
        let pat = DvbpsiPat {
            ts_id: 1,
            version: 0,
            current_next: true,
            programs: vec![DvbpsiPatProgram {
                number: 1,
                pid: 0x100,
            }],
        };
        pat_callback(&mut demux, &pat).unwrap();

        let pmt = DvbpsiPmt {
            program_number: 1,
            version: 2,
            current_next: true,
            pcr_pid: 0x101,
            descriptors: vec![DvbpsiDescriptor::new(0x05, b"HDMV".to_vec())],
            es_list: vec![
                DvbpsiPmtEs {
                    stream_type: 0x1B, // H.264
                    pid: 0x1011,
                    descriptors: vec![DvbpsiDescriptor::new(0x28, vec![0x64, 0x00, 0x29, 0x00])],
                },
                DvbpsiPmtEs {
                    stream_type: 0x86, // HDMV DTS-HD Master Audio
                    pid: 0x1100,
                    descriptors: vec![DvbpsiDescriptor::new(
                        0x0a,
                        vec![b'e', b'n', b'g', 0x00],
                    )],
                },
            ],
        };

        pmt_callback(&mut demux, &pmt).unwrap();
        assert_eq!(demux.standard, TsStandard::Mpeg);
        assert_eq!(demux.pmt_es_count, 2);

        let v_stream = demux.peek_pid(0x1011).unwrap().stream.as_ref().unwrap();
        assert_eq!(v_stream.es.fmt.cat, EsCategory::Video);
        assert_eq!(v_stream.es.fmt.codec, VLC_CODEC_H264);
        assert_eq!(v_stream.es.fmt.profile, 0x64);
        assert_eq!(v_stream.es.fmt.level, 0x29);

        let a_stream = demux.peek_pid(0x1100).unwrap().stream.as_ref().unwrap();
        assert_eq!(a_stream.es.fmt.cat, EsCategory::Audio);
        assert_eq!(a_stream.es.fmt.codec, VLC_CODEC_DTS);
        assert_eq!(a_stream.es.fmt.profile, PROFILE_DTS_HD);
        assert_eq!(a_stream.es.fmt.language.as_deref(), Some("eng"));

        send_capmt_update(&mut demux, 0x100);
        assert_eq!(demux.sent_capmts.len(), 1);
        assert_eq!(demux.sent_capmts[0].es_list.len(), 2);
    }

    #[test]
    fn opus_setup_and_ttml_and_user_pmt() {
        let mut opus_fmt = EsFormat::default();
        // channel_config_code = 6 (5.1 surround)
        opus_setup(&[0x80, 6], &mut opus_fmt).expect("5.1 opus config should succeed");
        assert_eq!(opus_fmt.cat, EsCategory::Audio);
        assert_eq!(opus_fmt.codec, VLC_CODEC_OPUS);
        assert_eq!(opus_fmt.audio.channels, 6);
        assert_eq!(opus_fmt.audio.rate, 48_000);
        assert!(opus_fmt.extra.starts_with(b"OpusHead"));

        let mut ttml_fmt = EsFormat::default();
        // TTML descriptor: reserved(1), lang(3), subtitle_purpose<<2(1), flags(1), dummy(3)
        let ttml_dr = DvbpsiDescriptor::new(
            0x7F,
            vec![0x20, b'f', b'r', b'a', 0x10 << 2, 0x00, 0x00, 0x00, 0x00],
        );
        setup_ttml_extended_descriptor(&ttml_dr, &mut ttml_fmt);
        assert_eq!(ttml_fmt.language.as_deref(), Some("fra"));
        assert_eq!(
            ttml_fmt.description.as_deref(),
            Some(DESC_SUBS_HEARING_IMPAIRED)
        );

        let mut demux = TsDemuxState::default();
        user_pmt(&mut demux, "0x42:7=101:video=h264,102:audio=a52 ,101:pcr")
            .expect("user_pmt should parse");
        assert!(demux.user_pmt);
        let pmt = demux.peek_pid(0x42).unwrap().pmt.as_ref().unwrap();
        assert_eq!(pmt.number, 7);
        assert_eq!(pmt.pid_pcr, 101);
        assert_eq!(
            demux.peek_pid(101).unwrap().stream.as_ref().unwrap().es.fmt.codec,
            VLC_CODEC_H264
        );
    }

    #[test]
    fn iso13818_string_tables_and_packet_push() {
        assert_eq!(
            iso13818_1_get_stream_type_description(0x1B),
            "AVC video stream as defined in ITU-T Rec. H.264"
        );
        assert_eq!(
            iso13818_1_get_descriptor_description(0x05),
            "Registration"
        );
        assert_eq!(
            arib_b10_get_pmt_descriptor_description(0xFD),
            Some("Source Coding")
        );

        let mut pid = TsPid::new(TS_PSI_PAT_PID);
        pid.pid_type = TsPidType::Pat;
        pid.pat = Some(TsPat::default());
        let mut pkt = vec![0xFFu8; 188];
        pkt[0] = 0x47;
        pkt[1] = 0x40; // PUSI
        pkt[2] = 0x00;
        pkt[3] = 0x10; // payload only
        pkt[4] = 0x00; // pointer field
        pkt[5] = 0x00; // table_id
        pkt[6] = 0xB0;
        pkt[7] = 0x05; // section length = 5 -> total 8 bytes
        let sec = ts_psi_packet_push(&mut pid, &pkt).expect("section should complete");
        assert_eq!(sec.len(), 8);
        assert_eq!(sec[0], 0x00);
    }
}
