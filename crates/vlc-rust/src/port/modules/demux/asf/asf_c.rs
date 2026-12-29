//! Pure-Rust port of `videolan/vlc` `modules/demux/asf/asf.c` — ASF/WMV/WMA demuxer.
//!
//! Upstream source: `modules/demux/asf/asf.c` (and companion definitions from
//! `modules/demux/asf/asfpacket.h`, `modules/demux/asf/libasf.h`, and
//! `modules/demux/asf/libasf_guid.h`).
//!
//! Copyright (C) 2002-2004, 2006-2008, 2010 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream `videolan/vlc`.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Maximum ASF stream number (stored on 7 bits: 0..=127).
pub const ASF_MAX_STREAMNUMBER: usize = 127;

/// Total number of addressable ASF track slots (`ASF_MAX_STREAMNUMBER + 1`).
pub const MAX_ASF_TRACKS: usize = ASF_MAX_STREAMNUMBER + 1;

/// Sentinel indicating preroll should start from the current packet timestamp.
pub const ASFPACKET_PREROLL_FROM_CURRENT: VlcTick = -1;

/// Alias matching `ASF_PREROLL_FROM_CURRENT` in `asf.c`.
pub const ASF_PREROLL_FROM_CURRENT: VlcTick = ASFPACKET_PREROLL_FROM_CURRENT;

/// Demux pacing chunk (`VLC_TICK_FROM_MS(100)`).
pub const ASF_DEMUX_CHUNK: VlcTick = vlc_tick_from_ms(100);

/// Size in bytes of the ASF Data Object header before packet payloads begin.
pub const ASF_DATA_OBJECT_HEADER_SIZE: u64 = 50;

/// File Properties flags: live broadcast stream.
pub const ASF_FILE_PROPERTIES_BROADCAST: u32 = 0x01;

/// File Properties flags: seekable stream.
pub const ASF_FILE_PROPERTIES_SEEKABLE: u32 = 0x02;

/// Stream Properties flags: stream payload is encrypted.
pub const ASF_STREAM_PROPERTIES_ENCRYPTED: u16 = 0x8000;

/// Minimum byte sizes for WAVEFORMATEX (minus cbSize) and BITMAPINFOHEADER.
pub const WAVEFORMATEX_MIN_SIZE: usize = 16;
pub const WAVEFORMATEX_SIZE: usize = 18;
pub const BITMAPINFOHEADER_SIZE: usize = 40;
pub const VIDEO_TYPE_SPECIFIC_HEADER_OFFSET: usize = 11;
pub const BINARY_TYPE_SPECIFIC_HEADER_SIZE: usize = 64;

/// Common WAVE format tags checked explicitly by `asf.c`.
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;

/// ES priority constants matching `vlc_es.h`.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// Codec FourCC constants used by `asf.c`.
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_FOURCC_DVR: VlcFourcc = VlcFourcc::from_bytes(*b"DVR ");

/// ASF 100-nanosecond timestamp unit (`msftime_t`).
pub type MsfTime = u64;

/// Convert `MsfTime` (100ns units) to `VlcTick` (microseconds).
#[inline]
pub const fn vlc_tick_from_msftime(t: MsfTime) -> VlcTick {
    (t / 10) as VlcTick
}

/// Convert `VlcTick` (microseconds) to `MsfTime` (100ns units).
#[inline]
pub const fn msftime_from_vlc_tick(t: VlcTick) -> MsfTime {
    if t <= 0 {
        0
    } else {
        (t as u64).saturating_mul(10)
    }
}

/// Convert whole seconds to `MsfTime` (100ns units).
#[inline]
pub const fn msftime_from_sec(sec: u64) -> MsfTime {
    sec.saturating_mul(10_000_000)
}

/// 128-bit ASF GUID (`vlc_guid_t`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AsfGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl AsfGuid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Parse a little-endian GUID from a 16-byte slice (`ASF_GetGUID`).
    pub fn from_le_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 16 {
            return None;
        }
        Some(Self {
            data1: u32::from_le_bytes([data[0], data[1], data[2], data[3]]),
            data2: u16::from_le_bytes([data[4], data[5]]),
            data3: u16::from_le_bytes([data[6], data[7]]),
            data4: [
                data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
            ],
        })
    }

    /// Serialize this GUID into its 16-byte little-endian ASF representation.
    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }
}

impl fmt::Debug for AsfGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AsfGuid({self})")
    }
}

impl fmt::Display for AsfGuid {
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

// Well-known ASF GUIDs from `libasf_guid.h` referenced by `asf.c`.
pub const ASF_OBJECT_HEADER_GUID: AsfGuid =
    AsfGuid::new(0x75B2_2630, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub const ASF_OBJECT_DATA_GUID: AsfGuid =
    AsfGuid::new(0x75B2_2636, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub const ASF_OBJECT_SIMPLE_INDEX_GUID: AsfGuid =
    AsfGuid::new(0x3300_0890, 0xE5B1, 0x11CF, [0x89, 0xF4, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xCB]);
pub const ASF_OBJECT_FILE_PROPERTIES_GUID: AsfGuid =
    AsfGuid::new(0x8CAB_DCA1, 0xA947, 0x11CF, [0x8E, 0xE4, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_STREAM_PROPERTIES_GUID: AsfGuid =
    AsfGuid::new(0xB7DC_0791, 0xA9B7, 0x11CF, [0x8E, 0xE6, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_HEADER_EXTENSION_GUID: AsfGuid =
    AsfGuid::new(0x5FBF_03B5, 0xA92E, 0x11CF, [0x8E, 0xE3, 0x00, 0xC0, 0x0C, 0x20, 0x53, 0x65]);
pub const ASF_OBJECT_CONTENT_DESCRIPTION_GUID: AsfGuid =
    AsfGuid::new(0x75B2_2633, 0x668E, 0x11CF, [0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C]);
pub const ASF_OBJECT_EXTENDED_CONTENT_DESCRIPTION_GUID: AsfGuid =
    AsfGuid::new(0xD2D0_A440, 0xE307, 0x11D2, [0x97, 0xF0, 0x00, 0xA0, 0xC9, 0x5E, 0xA8, 0x50]);
pub const ASF_OBJECT_ADVANCED_MUTUAL_EXCLUSION_GUID: AsfGuid =
    AsfGuid::new(0xA086_49CF, 0x4775, 0x4670, [0x8A, 0x16, 0x6E, 0x35, 0x35, 0x75, 0x66, 0xCD]);
pub const ASF_OBJECT_BITRATE_MUTUAL_EXCLUSION_GUID: AsfGuid =
    AsfGuid::new(0xD6E2_29DC, 0x35DA, 0x11D1, [0x90, 0x34, 0x00, 0xA0, 0xC9, 0x03, 0x49, 0xBE]);
pub const ASF_OBJECT_EXTENDED_STREAM_PROPERTIES_GUID: AsfGuid =
    AsfGuid::new(0x14E6_A5CB, 0xC672, 0x4332, [0x83, 0x99, 0xA9, 0x69, 0x52, 0x06, 0x5B, 0x5A]);
pub const ASF_OBJECT_LANGUAGE_LIST_GUID: AsfGuid =
    AsfGuid::new(0x7C43_46A9, 0xEFE0, 0x4BFC, [0xB2, 0x29, 0x39, 0x3E, 0xDE, 0x41, 0x5C, 0x85]);
pub const ASF_OBJECT_CONTENT_ENCRYPTION_GUID: AsfGuid =
    AsfGuid::new(0x2211_B3FB, 0xBD23, 0x11D2, [0xB4, 0xB7, 0x00, 0xA0, 0xC9, 0x55, 0xFC, 0x6E]);
pub const ASF_OBJECT_EXTENDED_CONTENT_ENCRYPTION_GUID: AsfGuid =
    AsfGuid::new(0x298A_E614, 0x2622, 0x4C17, [0xB9, 0x35, 0xDA, 0xE0, 0x7E, 0xE9, 0x28, 0x9C]);
pub const ASF_OBJECT_ADVANCED_CONTENT_ENCRYPTION_GUID: AsfGuid =
    AsfGuid::new(0x4305_8533, 0x6981, 0x49E6, [0x9B, 0x74, 0xAD, 0x12, 0xCB, 0x86, 0xD5, 0x8C]);
pub const ASF_OBJECT_STREAM_TYPE_AUDIO: AsfGuid =
    AsfGuid::new(0xF869_9E40, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
pub const ASF_OBJECT_STREAM_TYPE_VIDEO: AsfGuid =
    AsfGuid::new(0xBC19_EFC0, 0x5B4D, 0x11CF, [0xA8, 0xFD, 0x00, 0x80, 0x5F, 0x5C, 0x44, 0x2B]);
pub const ASF_OBJECT_STREAM_TYPE_BINARY: AsfGuid =
    AsfGuid::new(0x3AFB_65E2, 0x47EF, 0x40F2, [0xAC, 0x2C, 0x70, 0xA9, 0x0D, 0x71, 0xD3, 0x43]);
pub const ASF_OBJECT_EXTENDED_STREAM_TYPE_AUDIO: AsfGuid =
    AsfGuid::new(0x3117_8C9D, 0x03E1, 0x4528, [0xB5, 0x82, 0x3D, 0xF9, 0xDB, 0x22, 0xF5, 0x03]);
pub const ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID: AsfGuid =
    AsfGuid::new(0xFD3C_C02A, 0x06DB, 0x4CFA, [0x80, 0x1C, 0x72, 0x12, 0xD3, 0x87, 0x45, 0xE4]);

#[inline]
fn read_u16_le(buf: &[u8], off: usize) -> Option<u16> {
    let s = buf.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

#[inline]
fn read_u32_le(buf: &[u8], off: usize) -> Option<u32> {
    let s = buf.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Map a Windows WAVE format tag (`wFormatTag`) to a VLC FourCC (`wf_tag_to_fourcc`).
pub fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x0001 => VlcFourcc::from_bytes(*b"araw"),
        0x0002 => VlcFourcc::from_bytes(*b"ms\x00\x02"),
        0x0006 => VlcFourcc::from_bytes(*b"alaw"),
        0x0007 => VlcFourcc::from_bytes(*b"ulaw"),
        0x0011 => VlcFourcc::from_bytes(*b"ms\x00\x11"),
        0x0050 => VlcFourcc::from_bytes(*b"mpga"),
        0x0055 => VlcFourcc::from_bytes(*b"mp3 "),
        0x00FF | 0x1600 | 0x1610 => VLC_CODEC_MP4A,
        0x0160 => VlcFourcc::from_bytes(*b"WMA1"),
        0x0161 => VlcFourcc::from_bytes(*b"WMA2"),
        0x0162 => VlcFourcc::from_bytes(*b"WMAP"),
        0x0163 => VlcFourcc::from_bytes(*b"WMAL"),
        0x2000 => VLC_CODEC_A52,
        0x2001 => VlcFourcc::from_bytes(*b"dts "),
        _ => VlcFourcc::default(),
    }
}

/// Audio stream parameters (`audio_format_t` subset used by `asf.c`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfEsAudioFormat {
    pub channels: u16,
    pub rate: u32,
    pub blockalign: u16,
    pub bitspersample: u16,
}

/// Video stream parameters (`video_format_t` subset used by `asf.c`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfEsVideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Elementary stream format descriptor (`es_format_t` equivalent for ASF).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsfEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: Option<VlcFourcc>,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub packetized: bool,
    pub language: Option<String>,
    pub priority: i32,
    pub id: i32,
    pub audio: AsfEsAudioFormat,
    pub video: AsfEsVideoFormat,
}

impl AsfEsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: None,
            bitrate: 0,
            extra: Vec::new(),
            packetized: true,
            language: None,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            id: -1,
            audio: AsfEsAudioFormat::default(),
            video: AsfEsVideoFormat::default(),
        }
    }
}

/// ASF File Properties object (`asf_object_file_properties_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfFileProperties {
    pub file_id: AsfGuid,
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

impl AsfFileProperties {
    pub fn is_seekable(&self) -> bool {
        (self.flags & ASF_FILE_PROPERTIES_SEEKABLE) != 0
    }

    pub fn is_broadcast(&self) -> bool {
        (self.flags & ASF_FILE_PROPERTIES_BROADCAST) != 0
    }
}

/// ASF Stream Properties object (`asf_object_stream_properties_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfStreamProperties {
    pub stream_type: AsfGuid,
    pub error_correction_type: AsfGuid,
    pub time_offset: MsfTime,
    pub flags: u16,
    pub stream_number: u8,
    pub type_specific_data: Vec<u8>,
    pub error_correction_data: Vec<u8>,
}

/// ASF Payload Extension System entry (`asf_payload_extension_system_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfPayloadExtensionSystem {
    pub extension_id: AsfGuid,
    pub data_size: u16,
    pub info: Vec<u8>,
}

/// ASF Extended Stream Properties object (`asf_object_extended_stream_properties_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfExtendedStreamProperties {
    pub start_time: u64,
    pub end_time: u64,
    pub data_bitrate: u32,
    pub buffer_size: u32,
    pub initial_buffer_fullness: u32,
    pub flags: u32,
    pub stream_number: u16,
    pub language_index: u16,
    pub average_time_per_frame: MsfTime,
    pub payload_extensions: Vec<AsfPayloadExtensionSystem>,
}

/// ASF Simple Index entry (`asf_index_entry_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct AsfIndexEntry {
    pub packet_number: u32,
    pub packet_count: u16,
}

/// ASF Simple Index object (`asf_object_index_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfSimpleIndex {
    pub file_id: AsfGuid,
    pub index_entry_time_interval: MsfTime,
    pub max_packet_count: u32,
    pub entries: Vec<AsfIndexEntry>,
}

/// ASF Timecode Index entry (`asf_timecode_entry_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct AsfTimecodeEntry {
    pub packet_number: u32,
    /// Presentation time in milliseconds.
    pub timecode_ms: u32,
}

/// ASF Timecode Index object (`asf_object_timecode_index_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfTimecodeIndex {
    pub index_entry_time_interval: u32,
    pub max_packet_count: u32,
    pub entries: Vec<AsfTimecodeEntry>,
}

/// ASF Metadata record (`asf_metadata_record_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfMetadataRecord {
    pub stream: u16,
    pub record_type: u16,
    pub name: String,
    pub val: u64,
    pub data: Vec<u8>,
}

/// ASF Content Description object (`asf_object_content_description_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfContentDescription {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub description: Option<String>,
    pub rating: Option<String>,
}

/// ASF Extended Content Description object (`asf_object_extended_content_description_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfExtendedContentDescription {
    pub entries: Vec<(String, String)>,
}

/// ASF Data Object bounds (`asf_object_data_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfDataObject {
    pub object_pos: u64,
    pub object_size: u64,
    pub total_data_packets: u64,
}

/// Parsed ASF header/root snapshot consumed by `DemuxInit` (`asf_object_root_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfRoot {
    pub file_properties: AsfFileProperties,
    pub data: AsfDataObject,
    pub streams: Vec<AsfStreamProperties>,
    pub extended_streams: Vec<AsfExtendedStreamProperties>,
    pub simple_index: Option<AsfSimpleIndex>,
    pub timecode_index: Option<AsfTimecodeIndex>,
    pub languages: Vec<String>,
    pub advanced_mutual_exclusions: Vec<Vec<u16>>,
    pub bitrate_mutual_exclusions: Vec<Vec<u16>>,
    pub metadata: Vec<AsfMetadataRecord>,
    pub content_description: Option<AsfContentDescription>,
    pub extended_content_description: Option<AsfExtendedContentDescription>,
    pub has_content_encryption: bool,
    pub has_extended_content_encryption: bool,
    pub has_advanced_content_encryption: bool,
}

impl AsfRoot {
    pub fn is_drm_protected(&self) -> bool {
        self.has_content_encryption
            || self.has_extended_content_encryption
            || self.has_advanced_content_encryption
    }
}

/// Seekpoint built from the WM Timecode Index (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsfSeekpoint {
    pub time_offset: VlcTick,
    pub name: String,
}

/// Track packet reassembly & deduplication state (`asf_track_info_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AsfTrackInfo {
    pub stream_number: u8,
    pub cat: EsCategory,
    pub partial_frame: Option<VlcFrame>,
    pub sp: Option<AsfStreamProperties>,
    pub esp: Option<AsfExtendedStreamProperties>,
    pub pkt: u32,
    pub pkt_count: u32,
}

impl AsfTrackInfo {
    pub fn reset(&mut self) {
        self.partial_frame = None;
        self.pkt = 0;
        self.pkt_count = 0;
    }
}

/// Per-stream state inside `demux_sys_t` (`asf_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AsfTrack {
    pub cat: EsCategory,
    pub es_id: Option<usize>,
    pub fmt: Option<AsfEsFormat>,
    pub selected: bool,
    pub time: VlcTick,
    pub info: AsfTrackInfo,
    pub queue: VecDeque<VlcFrame>,
}

impl AsfTrack {
    pub fn new(sp: AsfStreamProperties) -> Self {
        let stream_number = sp.stream_number;
        let mut info = AsfTrackInfo::default();
        info.stream_number = stream_number;
        info.sp = Some(sp);
        Self {
            cat: EsCategory::Unknown,
            es_id: None,
            fmt: None,
            selected: false,
            time: VLC_TICK_INVALID,
            info,
            queue: VecDeque::new(),
        }
    }

    pub fn flush_queue(&mut self) {
        self.info.reset();
        self.queue.clear();
    }
}

/// Exclusion priority list (`asf_es_priorities_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsfEsPriorities {
    pub stream_numbers: Vec<u16>,
}

/// ES category exclusivity policy (`ES_OUT_SET_ES_CAT_POLICY`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EsCatPolicy {
    Auto,
    Exclusive,
}

/// Control queries handled by `AsfDemuxer::control` (`DEMUX_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum AsfControlQuery {
    GetLength,
    GetTime,
    SetTime(VlcTick),
    SetEs(i32),
    SetEsList,
    GetPosition,
    SetPosition(f64),
    GetMeta,
    GetTitleInfo,
    SetTitle(i32),
    SetSeekpoint(i32),
    CanSeek,
}

/// Responses from `AsfDemuxer::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum AsfControlResult {
    Ok,
    Length(VlcTick),
    Time(VlcTick),
    Position(f64),
    Meta(VlcMeta),
    TitleInfo(Vec<AsfSeekpoint>),
    CanSeek(bool),
    SeekOffset(u64),
}

/// Events emitted by the ASF demuxer toward `es_out` / `stream`.
#[derive(Debug, Clone, PartialEq)]
pub enum AsfDemuxEvent {
    AddEs {
        track_id: usize,
        fmt: AsfEsFormat,
    },
    DelEs {
        track_id: usize,
    },
    SetEsState {
        track_id: usize,
        selected: bool,
    },
    SetEsFmt {
        track_id: usize,
        fmt: AsfEsFormat,
    },
    SetEsCatPolicy {
        cat: EsCategory,
        policy: EsCatPolicy,
    },
    SetPcr(VlcTick),
    ResetPcr,
    SetNextDisplayTime(VlcTick),
    SendFrame {
        track_id: usize,
        frame: VlcFrame,
    },
    SeekStream(u64),
}

/// Demux step outcome (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AsfDemuxStatus {
    Success,
    Eof,
}

/// Check the first 16 bytes of a stream for the ASF Header Object GUID (`Open`).
pub fn asf_check_header(peek: &[u8]) -> bool {
    match AsfGuid::from_le_bytes(peek) {
        Some(guid) => guid == ASF_OBJECT_HEADER_GUID,
        None => false,
    }
}

/// Collect excluded stream numbers from an Advanced/Bitrate Mutual Exclusion list,
/// preserving index 0 (highest priority) and marking indices `1..` as non-defaultable.
pub fn asf_fillup_es_priorities_ex(
    track_count: usize,
    exclusion_lists: &[Vec<u16>],
) -> AsfEsPriorities {
    let mut prios = AsfEsPriorities::default();
    let Some(first) = exclusion_lists.first() else {
        return prios;
    };
    if first.is_empty() {
        return prios;
    }
    for (i, &stream_num) in first.iter().enumerate().skip(1) {
        if prios.stream_numbers.len() > track_count || i > track_count {
            break;
        }
        prios.stream_numbers.push(stream_num);
    }
    prios
}

/// Parse an ASF audio `WAVEFORMATEX` type-specific payload (`asf.c` lines 1033-1066, 1179-1217).
pub fn asf_parse_audio_waveformat(
    data: &[u8],
    is_extended_audio: bool,
) -> VlcResult<AsfEsFormat> {
    if data.len() < WAVEFORMATEX_MIN_SIZE {
        return Err(VlcError::InvalidArg(
            "ASF audio type-specific data shorter than WAVEFORMATEX".into(),
        ));
    }

    let format_tag = read_u16_le(data, 0).ok_or_else(|| VlcError::InvalidArg("format".into()))?;
    let codec = if is_extended_audio && format_tag == 0 {
        VLC_CODEC_A52
    } else {
        wf_tag_to_fourcc(format_tag)
    };

    let channels = read_u16_le(data, 2).ok_or_else(|| VlcError::InvalidArg("channels".into()))?;
    if channels > 255 {
        return Err(VlcError::InvalidArg(
            "audio channel count overflow (> 255)".into(),
        ));
    }

    let rate = read_u32_le(data, 4).ok_or_else(|| VlcError::InvalidArg("rate".into()))?;
    let avg_bytes_per_sec =
        read_u32_le(data, 8).ok_or_else(|| VlcError::InvalidArg("bitrate".into()))?;
    let bitrate_u64 = u64::from(avg_bytes_per_sec) * 8;
    let bitrate = u32::try_from(bitrate_u64).map_err(|_| {
        VlcError::InvalidArg("audio bitrate overflow (> u32::MAX)".into())
    })?;

    let blockalign =
        read_u16_le(data, 12).ok_or_else(|| VlcError::InvalidArg("blockalign".into()))?;
    let bitspersample =
        read_u16_le(data, 14).ok_or_else(|| VlcError::InvalidArg("bitspersample".into()))?;

    let mut fmt = AsfEsFormat::init(EsCategory::Audio, codec);
    fmt.audio.channels = channels;
    fmt.audio.rate = rate;
    fmt.bitrate = bitrate;
    fmt.audio.blockalign = blockalign;
    fmt.audio.bitspersample = bitspersample;

    let min_extra_len = if is_extended_audio {
        WAVEFORMATEX_SIZE + 1
    } else {
        WAVEFORMATEX_SIZE
    };
    if data.len() > min_extra_len
        && format_tag != WAVE_FORMAT_MPEGLAYER3
        && format_tag != WAVE_FORMAT_MPEG
    {
        let cb_size = usize::from(read_u16_le(data, 16).unwrap_or(0));
        let avail = data.len().saturating_sub(WAVEFORMATEX_SIZE);
        let extra_len = cb_size.min(avail).min(i32::MAX as usize);
        fmt.extra = data[WAVEFORMATEX_SIZE..WAVEFORMATEX_SIZE + extra_len].to_vec();
    }

    Ok(fmt)
}

/// Parse an ASF video `BITMAPINFOHEADER` type-specific payload (`asf.c` lines 1067-1151).
pub fn asf_parse_video_bmih(
    type_specific_data: &[u8],
    esp: Option<&AsfExtendedStreamProperties>,
    metadata: &[AsfMetadataRecord],
    stream_number: u8,
) -> VlcResult<AsfEsFormat> {
    if type_specific_data.len() < VIDEO_TYPE_SPECIFIC_HEADER_OFFSET + BITMAPINFOHEADER_SIZE {
        return Err(VlcError::InvalidArg(
            "ASF video type-specific data shorter than BITMAPINFOHEADER".into(),
        ));
    }

    let p_data = &type_specific_data[VIDEO_TYPE_SPECIFIC_HEADER_OFFSET..];
    let fourcc = VlcFourcc::from_bytes([p_data[16], p_data[17], p_data[18], p_data[19]]);
    let mut fmt = AsfEsFormat::init(EsCategory::Video, fourcc);

    let width = read_u32_le(p_data, 4).ok_or_else(|| VlcError::InvalidArg("width".into()))?;
    let height = read_u32_le(p_data, 8).ok_or_else(|| VlcError::InvalidArg("height".into()))?;
    fmt.video.width = width;
    fmt.video.height = height;
    fmt.video.visible_width = width;
    fmt.video.visible_height = height;

    if let Some(ext) = esp {
        if ext.average_time_per_frame > 0 {
            let base = u32::try_from(ext.average_time_per_frame).map_err(|_| {
                VlcError::InvalidArg("video frame_rate_base overflow".into())
            })?;
            fmt.video.frame_rate = 10_000_000;
            fmt.video.frame_rate_base = base;
        }
    }

    if fmt.codec == VLC_FOURCC_DVR {
        fmt.codec = VLC_CODEC_MPGV;
    }

    if p_data.len() > BITMAPINFOHEADER_SIZE {
        let bi_size = read_u32_le(p_data, 0).unwrap_or(0) as usize;
        let avail = p_data.len() - BITMAPINFOHEADER_SIZE;
        let extra_len = bi_size.min(avail);
        fmt.extra = p_data[BITMAPINFOHEADER_SIZE..BITMAPINFOHEADER_SIZE + extra_len].to_vec();
    }

    // Look for AspectRatioX / AspectRatioY in metadata.
    let mut aspect_x: u32 = 0;
    let mut aspect_y: u32 = 0;
    let stream_u16 = u16::from(stream_number);
    for rec in metadata {
        if rec.name == "AspectRatioX" {
            if (aspect_x == 0 && rec.stream == 0) || rec.stream == stream_u16 {
                aspect_x = u32::try_from(rec.val).map_err(|_| {
                    VlcError::InvalidArg("AspectRatioX overflow".into())
                })?;
            }
        } else if rec.name == "AspectRatioY" {
            if (aspect_y == 0 && rec.stream == 0) || rec.stream == stream_u16 {
                aspect_y = u32::try_from(rec.val).map_err(|_| {
                    VlcError::InvalidArg("AspectRatioY overflow".into())
                })?;
            }
        }
    }
    if aspect_x != 0 && aspect_y != 0 {
        fmt.video.sar_num = aspect_x;
        fmt.video.sar_den = aspect_y;
    }

    Ok(fmt)
}

/// Parse an ASF binary stream type-specific payload (`asf.c` lines 1152-1222).
pub fn asf_parse_binary_stream_format(type_specific_data: &[u8]) -> VlcResult<AsfEsFormat> {
    if type_specific_data.len() < BINARY_TYPE_SPECIFIC_HEADER_SIZE {
        return Ok(AsfEsFormat::init(EsCategory::Unknown, VlcFourcc::default()));
    }

    let major_type = AsfGuid::from_le_bytes(&type_specific_data[0..16])
        .ok_or_else(|| VlcError::InvalidArg("missing major media type GUID".into()))?;
    let _subtype = AsfGuid::from_le_bytes(&type_specific_data[16..32]);
    let _format_type = AsfGuid::from_le_bytes(&type_specific_data[44..60]);
    let payload = &type_specific_data[BINARY_TYPE_SPECIFIC_HEADER_SIZE..];

    if major_type == ASF_OBJECT_EXTENDED_STREAM_TYPE_AUDIO
        && payload.len() >= WAVEFORMATEX_MIN_SIZE
    {
        asf_parse_audio_waveformat(payload, true)
    } else {
        Ok(AsfEsFormat::init(EsCategory::Unknown, VlcFourcc::default()))
    }
}

/// Resolve and strip regional suffix (`en-US` -> `en`) from a language entry.
pub fn asf_resolve_language(
    esp: Option<&AsfExtendedStreamProperties>,
    languages: &[String],
) -> Option<String> {
    let ext = esp?;
    let lang = languages.get(usize::from(ext.language_index))?;
    if lang.is_empty() {
        return None;
    }
    let base = match lang.split_once('-') {
        Some((prefix, _)) => prefix,
        None => lang.as_str(),
    };
    Some(base.to_string())
}

/// Populate `VlcMeta` from ASF Content Description & Extended Content Description objects.
pub fn asf_populate_meta(
    cd: Option<&AsfContentDescription>,
    ecd: Option<&AsfExtendedContentDescription>,
) -> VlcMeta {
    let mut meta = VlcMeta::new();

    if let Some(cd) = cd {
        if let Some(title) = cd.title.as_deref().filter(|s| !s.is_empty()) {
            meta.set("title", title);
        }
        if let Some(artist) = cd.artist.as_deref().filter(|s| !s.is_empty()) {
            meta.set("artist", artist);
        }
        if let Some(copyright) = cd.copyright.as_deref().filter(|s| !s.is_empty()) {
            meta.set("copyright", copyright);
        }
        if let Some(description) = cd.description.as_deref().filter(|s| !s.is_empty()) {
            meta.set("description", description);
        }
        if let Some(rating) = cd.rating.as_deref().filter(|s| !s.is_empty()) {
            meta.set("rating", rating);
        }
    }

    if let Some(ecd) = ecd {
        for (name, val) in &ecd.entries {
            let mapped = if name.starts_with("WM/AlbumTitle") {
                Some("album")
            } else if name.starts_with("WM/TrackNumber") {
                Some("track_number")
            } else if name.starts_with("WM/Year") {
                Some("date")
            } else if name.starts_with("WM/Genre") {
                Some("genre")
            } else if name.starts_with("WM/AlbumArtist") {
                Some("album_artist")
            } else if name.starts_with("WM/Publisher") {
                Some("publisher")
            } else if name.starts_with("WM/PartOfSet") {
                Some("disc_number")
            } else if name.starts_with("WM/IsCompilation") {
                Some("compilation")
            } else {
                None
            };

            if let Some(vlc_key) = mapped {
                meta.set(vlc_key, val);
            } else if !val.is_empty()
                && !val.starts_with('{')
                && !name.is_empty()
                && !name.starts_with('{')
            {
                meta.set(name, val);
            }
        }
    }

    meta
}

/// Build timecode seekpoints from the WM Timecode Index, skipping the first 2 header entries.
pub fn asf_build_timecode_seekpoints(tc: &AsfTimecodeIndex) -> Vec<AsfSeekpoint> {
    let mut seekpoints = Vec::new();
    for entry in tc.entries.iter().skip(2) {
        let tc_ms = entry.timecode_ms;
        let hours = tc_ms / 3_600_000;
        let mins = (tc_ms % 3_600_000) / 60_000;
        let secs = (tc_ms % 60_000) / 1_000;
        seekpoints.push(AsfSeekpoint {
            time_offset: vlc_tick_from_ms(i64::from(tc_ms)),
            name: format!("{hours}:{mins:02}:{secs:02}"),
        });
    }
    seekpoints
}

/// Compute ASF stream length (`VlcTick`) and global bitrate (`bps`) from File Properties.
pub fn asf_compute_duration_and_bitrate(
    fp: &AsfFileProperties,
    stream_size: u64,
    data_begin: u64,
    data_end: u64,
) -> (VlcTick, u64) {
    if fp.data_packets_count == 0 || fp.min_data_packet_size == 0 {
        return (0, 0);
    }

    let size = if data_end > 0 && stream_size > data_end {
        data_end
    } else {
        stream_size
    };

    let payload_span = size.saturating_sub(data_begin);
    let count = payload_span / u64::from(fp.min_data_packet_size);
    let play_tick = vlc_tick_from_msftime(fp.play_duration);

    let mut length = match (play_tick as i128).checked_mul(i128::from(count)) {
        Some(prod) => {
            let divided = prod / i128::from(fp.data_packets_count);
            VlcTick::try_from(divided).unwrap_or(0)
        }
        None => 0,
    };

    if length <= fp.preroll {
        (0, 0)
    } else {
        length -= fp.preroll;
        let bitrate = if length > 0 {
            let bits = u128::from(size)
                .saturating_mul(8)
                .saturating_mul(CLOCK_FREQ as u128);
            u64::try_from(bits / (length as u128)).unwrap_or(u64::MAX)
        } else {
            0
        };
        (length, bitrate)
    }
}

/// Main ASF demuxer state machine (`demux_sys_t` in `asf.c`).
#[derive(Debug, Clone)]
pub struct AsfDemuxer {
    pub time: VlcTick,
    pub sendtime: VlcTick,
    pub length: VlcTick,
    pub bitrate: u64,
    pub eos: bool,
    pub eof: bool,

    pub root: Option<AsfRoot>,
    pub track_count: usize,
    pub tracks: Vec<Option<AsfTrack>>,

    pub data_begin: u64,
    pub data_end: u64,

    pub has_index: bool,
    pub can_fastseek: bool,
    pub pcr_sent: bool,
    pub seek_track: u8,
    pub access_selected_track: [u8; 5],
    pub wait_keyframe: u32,

    pub preroll_start: VlcTick,
    pub dedup: bool,
    pub can_hold_multiple_packets: bool,

    pub meta: VlcMeta,
    pub seekpoints: Vec<AsfSeekpoint>,
    pub pending_events: Vec<AsfDemuxEvent>,
}

impl Default for AsfDemuxer {
    fn default() -> Self {
        Self::new()
    }
}

impl AsfDemuxer {
    pub fn new() -> Self {
        Self {
            time: VLC_TICK_INVALID,
            sendtime: VLC_TICK_INVALID,
            length: 0,
            bitrate: 0,
            eos: false,
            eof: false,
            root: None,
            track_count: 0,
            tracks: vec![None; MAX_ASF_TRACKS],
            data_begin: 0,
            data_end: 0,
            has_index: false,
            can_fastseek: false,
            pcr_sent: false,
            seek_track: 0,
            access_selected_track: [0; 5],
            wait_keyframe: 0,
            preroll_start: 0,
            dedup: false,
            can_hold_multiple_packets: false,
            meta: VlcMeta::new(),
            seekpoints: Vec::new(),
            pending_events: Vec::new(),
        }
    }

    fn es_cat_index(cat: EsCategory) -> usize {
        match cat {
            EsCategory::Unknown => 0,
            EsCategory::Video => 1,
            EsCategory::Audio => 2,
            EsCategory::Spu => 3,
            EsCategory::Data => 4,
        }
    }

    /// Initialize demuxer state from a parsed `AsfRoot` (`DemuxInit`).
    pub fn demux_init(
        &mut self,
        root: AsfRoot,
        url: &str,
        stream_size: u64,
        can_fastseek: bool,
        access_selected_fn: impl Fn(u8) -> Option<bool>,
    ) -> VlcResult<()> {
        self.time = VLC_TICK_INVALID;
        self.sendtime = VLC_TICK_INVALID;
        self.length = 0;
        self.eos = false;
        self.eof = false;
        self.bitrate = 0;
        self.has_index = false;
        self.track_count = 0;
        self.seek_track = 0;
        self.pcr_sent = false;
        self.wait_keyframe = 0;
        self.tracks = vec![None; MAX_ASF_TRACKS];
        self.data_begin = 0;
        self.data_end = 0;
        self.preroll_start = 0;
        self.meta = VlcMeta::new();
        self.seekpoints.clear();
        self.can_fastseek = can_fastseek;

        let fp = &root.file_properties;
        if fp.min_data_packet_size != fp.max_data_packet_size || fp.min_data_packet_size == 0 {
            self.demux_end();
            return Err(VlcError::InvalidArg(
                "invalid file_properties packet sizes".into(),
            ));
        }

        if root.is_drm_protected() {
            self.demux_end();
            return Err(VlcError::Unsupported(
                "DRM protected streams are not supported".into(),
            ));
        }

        self.track_count = root.streams.len();
        if self.track_count == 0 {
            self.demux_end();
            return Err(VlcError::InvalidArg("cannot find any stream".into()));
        }

        let index_available = root
            .simple_index
            .as_ref()
            .is_some_and(|idx| !idx.entries.is_empty());

        let fmt_priorities_ex =
            asf_fillup_es_priorities_ex(self.track_count, &root.advanced_mutual_exclusions);
        let fmt_priorities_bitrate_ex =
            asf_fillup_es_priorities_ex(self.track_count, &root.bitrate_mutual_exclusions);

        let is_mms = url.len() >= 4 && url[..4].eq_ignore_ascii_case("mms:");
        let mut is_dvrms = false;

        if is_mms {
            self.pending_events.push(AsfDemuxEvent::SetEsCatPolicy {
                cat: EsCategory::Video,
                policy: EsCatPolicy::Exclusive,
            });
        }

        for (i_stream, sp) in root.streams.iter().enumerate() {
            let stream_idx = usize::from(sp.stream_number);
            if stream_idx >= MAX_ASF_TRACKS || self.tracks[stream_idx].is_some() {
                continue;
            }

            let mut tk = AsfTrack::new(sp.clone());

            if !is_mms {
                if let Some(false) = access_selected_fn(sp.stream_number) {
                    tk.cat = EsCategory::Unknown;
                    self.tracks[stream_idx] = Some(tk);
                    continue;
                }
            }

            let esp = root
                .extended_streams
                .iter()
                .find(|e| e.stream_number == u16::from(sp.stream_number))
                .cloned();
            tk.info.esp = esp.clone();

            if let Some(ref ext) = esp {
                for pe in &ext.payload_extensions {
                    if pe.extension_id == ASF_DVR_SAMPLEEXTENSION_TIMING_REP_DATA_GUID {
                        is_dvrms = true;
                        break;
                    }
                }
            }

            let mut fmt = if sp.stream_type == ASF_OBJECT_STREAM_TYPE_AUDIO
                && sp.type_specific_data.len() >= WAVEFORMATEX_MIN_SIZE
            {
                match asf_parse_audio_waveformat(&sp.type_specific_data, false) {
                    Ok(f) => f,
                    Err(e) => {
                        self.demux_end();
                        return Err(e);
                    }
                }
            } else if sp.stream_type == ASF_OBJECT_STREAM_TYPE_VIDEO
                && sp.type_specific_data.len()
                    >= VIDEO_TYPE_SPECIFIC_HEADER_OFFSET + BITMAPINFOHEADER_SIZE
            {
                let f = match asf_parse_video_bmih(
                    &sp.type_specific_data,
                    esp.as_ref(),
                    &root.metadata,
                    sp.stream_number,
                ) {
                    Ok(f) => f,
                    Err(e) => {
                        self.demux_end();
                        return Err(e);
                    }
                };
                self.has_index = index_available;
                f
            } else if sp.stream_type == ASF_OBJECT_STREAM_TYPE_BINARY
                && sp.type_specific_data.len() >= BINARY_TYPE_SPECIFIC_HEADER_SIZE
            {
                match asf_parse_binary_stream_format(&sp.type_specific_data) {
                    Ok(f) => f,
                    Err(e) => {
                        self.demux_end();
                        return Err(e);
                    }
                }
            } else {
                AsfEsFormat::init(EsCategory::Unknown, VlcFourcc::default())
            };

            if is_dvrms {
                fmt.original_fourcc = Some(VLC_FOURCC_DVR);
                fmt.packetized = false;
            }
            if fmt.codec == VLC_CODEC_MP4A {
                fmt.packetized = false;
            }

            tk.cat = fmt.cat;
            tk.info.cat = fmt.cat;

            if fmt.cat != EsCategory::Unknown {
                fmt.language = asf_resolve_language(esp.as_ref(), &root.languages);

                let stream_u16 = u16::from(sp.stream_number);
                let is_excluded = fmt_priorities_ex.stream_numbers.contains(&stream_u16)
                    || fmt_priorities_bitrate_ex
                        .stream_numbers
                        .contains(&stream_u16);
                fmt.priority = if is_excluded {
                    ES_PRIORITY_NOT_DEFAULTABLE
                } else {
                    ES_PRIORITY_SELECTABLE_MIN
                };

                let _ = i32::try_from(i_stream);
                fmt.id = i32::from(sp.stream_number);

                if fmt.cat == EsCategory::Video {
                    tk.fmt = Some(fmt.clone());
                }

                tk.es_id = Some(stream_idx);
                self.pending_events.push(AsfDemuxEvent::AddEs {
                    track_id: stream_idx,
                    fmt: fmt.clone(),
                });

                if let Some(true) = access_selected_fn(sp.stream_number) {
                    let cat_idx = Self::es_cat_index(fmt.cat);
                    self.access_selected_track[cat_idx] = sp.stream_number;
                }
            }

            self.tracks[stream_idx] = Some(tk);
        }

        self.data_begin = root.data.object_pos.saturating_add(ASF_DATA_OBJECT_HEADER_SIZE);
        if root.data.object_size > ASF_DATA_OBJECT_HEADER_SIZE {
            let end = root
                .data
                .object_pos
                .saturating_add(root.data.object_size);
            self.data_end = stream_size.min(end);
        } else {
            self.data_end = 0;
        }

        self.pending_events
            .push(AsfDemuxEvent::SeekStream(self.data_begin));

        let (len, br) =
            asf_compute_duration_and_bitrate(fp, stream_size, self.data_begin, self.data_end);
        self.length = len;
        self.bitrate = br;

        self.meta = asf_populate_meta(
            root.content_description.as_ref(),
            root.extended_content_description.as_ref(),
        );

        if let Some(ref tc) = root.timecode_index {
            self.seekpoints = asf_build_timecode_seekpoints(tc);
        }

        self.root = Some(root);
        self.can_hold_multiple_packets = false;
        Ok(())
    }

    /// Compute the number of frames to wait for a keyframe after seeking (`WaitKeyframe`).
    pub fn wait_keyframe(&mut self) {
        if self.seek_track == 0 {
            for tk in self.tracks.iter().flatten() {
                if tk.info.sp.is_some() && tk.cat == EsCategory::Video && tk.selected {
                    if let Some(ref sp) = tk.info.sp {
                        self.seek_track = sp.stream_number;
                        break;
                    }
                }
            }
        }

        if self.seek_track != 0 {
            if let Some(Some(tk)) = self.tracks.get(usize::from(self.seek_track)) {
                if let Some(ref esp) = tk.info.esp {
                    if esp.average_time_per_frame > 0 {
                        let max_wait = msftime_from_sec(if self.can_fastseek { 60 } else { 5 });
                        let frames = max_wait / esp.average_time_per_frame;
                        self.wait_keyframe = frames.min(u64::from(u32::MAX)) as u32;
                        return;
                    }
                }
                self.wait_keyframe = if self.can_fastseek { 25 * 30 } else { 25 * 5 };
            } else {
                self.wait_keyframe = 0;
            }
        } else {
            self.wait_keyframe = 0;
        }
    }

    /// Reset playback state prior to a seek (`SeekPrepare`).
    pub fn seek_prepare(&mut self) {
        self.eof = false;
        self.eos = false;
        self.pcr_sent = false;
        self.time = VLC_TICK_INVALID;
        self.sendtime = VLC_TICK_INVALID;
        self.preroll_start = ASFPACKET_PREROLL_FROM_CURRENT;

        for tk in self.tracks.iter_mut().flatten() {
            tk.flush_queue();
            tk.time = VLC_TICK_INVALID;
        }

        self.pending_events.push(AsfDemuxEvent::ResetPcr);
    }

    /// Seek using the ASF Simple Index (`SeekIndex`).
    pub fn seek_index(&mut self, date: VlcTick, pos: f32) -> VlcResult<u64> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing ASF root".into()))?;
        let target_date = if date < 0 {
            ((self.length as f64) * f64::from(pos)) as VlcTick
        } else {
            date
        };

        let preroll = root.file_properties.preroll;
        let min_pkt_size = u64::from(root.file_properties.min_data_packet_size);
        let index = root
            .simple_index
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing simple index".into()))?;

        if index.index_entry_time_interval == 0 {
            return Err(VlcError::Generic("zero simple index time interval".into()));
        }

        self.preroll_start = (target_date - preroll).max(0);

        let entry_idx =
            (msftime_from_vlc_tick(self.preroll_start) / index.index_entry_time_interval) as usize;
        let entry = index
            .entries
            .get(entry_idx)
            .ok_or_else(|| VlcError::Generic("incomplete index".into()))?;

        let offset = u64::from(entry.packet_number)
            .saturating_mul(min_pkt_size)
            .saturating_add(self.data_begin);

        self.wait_keyframe();

        self.pending_events.push(AsfDemuxEvent::SeekStream(offset));
        self.pending_events
            .push(AsfDemuxEvent::SetNextDisplayTime(VLC_TICK_0 + target_date));
        Ok(offset)
    }

    /// Handle demuxer control queries (`Control`).
    pub fn control(&mut self, query: AsfControlQuery) -> VlcResult<AsfControlResult> {
        match query {
            AsfControlQuery::GetLength => Ok(AsfControlResult::Length(self.length)),
            AsfControlQuery::GetTime => {
                if self.time == VLC_TICK_INVALID {
                    Err(VlcError::Generic("invalid current time".into()))
                } else {
                    Ok(AsfControlResult::Time(self.time))
                }
            }
            AsfControlQuery::SetTime(target) => {
                let seekable = self
                    .root
                    .as_ref()
                    .is_some_and(|r| r.file_properties.is_seekable());
                if !seekable {
                    return Err(VlcError::Generic("stream is not seekable".into()));
                }
                self.seek_prepare();
                if self.has_index && self.length != 0 {
                    if let Ok(off) = self.seek_index(target, -1.0) {
                        return Ok(AsfControlResult::SeekOffset(off));
                    }
                }
                self.wait_keyframe();
                let offset = self.estimate_offset_for_time(target);
                self.pending_events.push(AsfDemuxEvent::SeekStream(offset));
                Ok(AsfControlResult::SeekOffset(offset))
            }
            AsfControlQuery::SetEs(i) => {
                if i < 0 {
                    let target_cat = match -i {
                        1 => EsCategory::Video,
                        2 => EsCategory::Audio,
                        3 => EsCategory::Spu,
                        4 => EsCategory::Data,
                        _ => EsCategory::Unknown,
                    };
                    for tk in self.tracks.iter_mut().flatten() {
                        if tk.fmt.is_some() && tk.cat == target_cat {
                            tk.flush_queue();
                            tk.time = VLC_TICK_INVALID;
                        }
                    }
                    self.seek_track = 0;
                    if target_cat == EsCategory::Video {
                        self.wait_keyframe();
                    }
                } else {
                    let idx = i as usize;
                    let is_video = self
                        .tracks
                        .get(idx)
                        .and_then(|t| t.as_ref())
                        .is_some_and(|t| t.cat == EsCategory::Video);
                    self.seek_track = 0;
                    if is_video {
                        self.wait_keyframe();
                    }
                }
                Ok(AsfControlResult::Ok)
            }
            AsfControlQuery::SetEsList => Err(VlcError::Unsupported("SetEsList".into())),
            AsfControlQuery::GetPosition => {
                if self.time == VLC_TICK_INVALID {
                    return Err(VlcError::Generic("invalid current time".into()));
                }
                if self.length != 0 {
                    Ok(AsfControlResult::Position(
                        self.time as f64 / self.length as f64,
                    ))
                } else {
                    Err(VlcError::Generic("unknown length".into()))
                }
            }
            AsfControlQuery::SetPosition(pos) => {
                let can_seek = self.root.as_ref().is_some_and(|r| {
                    r.file_properties.is_seekable() || self.has_index
                });
                if !can_seek {
                    return Err(VlcError::Generic("stream cannot seek".into()));
                }
                self.seek_prepare();
                if self.has_index && self.length != 0 {
                    if let Ok(off) = self.seek_index(-1, pos as f32) {
                        return Ok(AsfControlResult::SeekOffset(off));
                    }
                }
                self.wait_keyframe();
                let clamped = pos.clamp(0.0, 1.0);
                let span = self.data_end.saturating_sub(self.data_begin);
                let offset = self.data_begin + ((span as f64) * clamped) as u64;
                self.pending_events.push(AsfDemuxEvent::SeekStream(offset));
                Ok(AsfControlResult::SeekOffset(offset))
            }
            AsfControlQuery::GetMeta => Ok(AsfControlResult::Meta(self.meta.clone())),
            AsfControlQuery::GetTitleInfo => {
                if self.seekpoints.is_empty() {
                    Err(VlcError::Generic("no seekpoints".into()))
                } else {
                    Ok(AsfControlResult::TitleInfo(self.seekpoints.clone()))
                }
            }
            AsfControlQuery::SetTitle(title) => {
                if title != 0 {
                    Err(VlcError::Generic("only one title".into()))
                } else {
                    Ok(AsfControlResult::Ok)
                }
            }
            AsfControlQuery::SetSeekpoint(idx) => {
                if idx < 0 || (idx as usize) >= self.seekpoints.len() {
                    return Err(VlcError::Generic("seekpoint out of range".into()));
                }
                let time_offset = self.seekpoints[idx as usize].time_offset;
                if time_offset == VLC_TICK_INVALID {
                    return Err(VlcError::Generic("invalid seekpoint time".into()));
                }
                self.seek_prepare();
                if self.has_index && self.length != 0 {
                    if let Ok(off) = self.seek_index(time_offset, -1.0) {
                        return Ok(AsfControlResult::SeekOffset(off));
                    }
                }
                if self.length > 0 {
                    let f_pos = (time_offset as f64 / self.length as f64).clamp(0.0, 1.0);
                    self.wait_keyframe();
                    let span = self.data_end.saturating_sub(self.data_begin);
                    let offset = self.data_begin + ((span as f64) * f_pos) as u64;
                    self.pending_events.push(AsfDemuxEvent::SeekStream(offset));
                    return Ok(AsfControlResult::SeekOffset(offset));
                }
                Err(VlcError::Generic("cannot seek to seekpoint".into()))
            }
            AsfControlQuery::CanSeek => {
                let can_seek = self.root.as_ref().is_some_and(|r| {
                    r.file_properties.is_seekable() || self.has_index
                });
                Ok(AsfControlResult::CanSeek(can_seek))
            }
        }
    }

    fn estimate_offset_for_time(&self, target: VlcTick) -> u64 {
        if self.length <= 0 || self.data_end <= self.data_begin {
            return self.data_begin;
        }
        let ratio = (target.max(0) as f64 / self.length as f64).clamp(0.0, 1.0);
        let span = self.data_end - self.data_begin;
        self.data_begin + ((span as f64) * ratio) as u64
    }

    /// Update video pixel/sample aspect ratio (`Packet_SetAR`).
    pub fn packet_set_ar(&mut self, stream_number: u8, ratio_x: u8, ratio_y: u8) {
        let Some(Some(tk)) = self.tracks.get_mut(usize::from(stream_number)) else {
            return;
        };
        let Some(ref mut fmt) = tk.fmt else {
            return;
        };
        let rx = u32::from(ratio_x);
        let ry = u32::from(ratio_y);
        if fmt.video.sar_num == rx && fmt.video.sar_den == ry {
            return;
        }
        fmt.video.sar_num = rx;
        fmt.video.sar_den = ry;
        if let Some(es_id) = tk.es_id {
            self.pending_events.push(AsfDemuxEvent::SetEsFmt {
                track_id: es_id,
                fmt: fmt.clone(),
            });
        }
    }

    /// Update global packet send time (`Packet_SetSendTime`).
    pub fn packet_set_send_time(&mut self, time: VlcTick) {
        self.sendtime = VLC_TICK_0 + time;
    }

    /// Update track timestamp (`Packet_UpdateTime`).
    pub fn packet_update_time(&mut self, stream_number: u8, time: VlcTick) {
        if let Some(Some(tk)) = self.tracks.get_mut(usize::from(stream_number)) {
            tk.time = VLC_TICK_0 + time;
        }
    }

    /// Access track info (`Packet_GetTrackInfo`).
    pub fn packet_get_track_info(&mut self, stream_number: u8) -> Option<&mut AsfTrackInfo> {
        self.tracks
            .get_mut(usize::from(stream_number))
            .and_then(|slot| slot.as_mut())
            .map(|tk| &mut tk.info)
    }

    /// Determine whether an incoming packet should be skipped (`Packet_DoSkip`).
    pub fn packet_do_skip(&mut self, stream_number: u8, packet_keyframe: bool) -> bool {
        let Some(Some(tk)) = self.tracks.get(usize::from(stream_number)) else {
            return true;
        };

        if self.wait_keyframe > 0 {
            if stream_number == self.seek_track {
                if !packet_keyframe {
                    self.wait_keyframe -= 1;
                    return true;
                } else {
                    self.wait_keyframe = 0;
                }
            } else {
                return true;
            }
        }

        tk.es_id.is_none()
    }

    /// Enqueue a gathered frame onto a track's output queue (`Packet_Enqueue`).
    pub fn packet_enqueue(&mut self, stream_number: u8, frame: VlcFrame) {
        if let Some(Some(tk)) = self.tracks.get_mut(usize::from(stream_number)) {
            tk.queue.push_back(frame);
        }
    }

    /// Dequeue and emit all frames with `dts <= next_time` (`Block_Dequeue`).
    pub fn block_dequeue(&mut self, next_time: VlcTick) -> bool {
        let mut tracks_have_data = false;

        for tk_slot in self.tracks.iter_mut() {
            let Some(tk) = tk_slot.as_mut() else {
                continue;
            };
            if !tk.queue.is_empty() {
                tracks_have_data = true;
            }
            while let Some(front) = tk.queue.front() {
                if front.dts > next_time {
                    break;
                }
                let frame = tk.queue.pop_front().expect("checked front");
                if !self.pcr_sent && self.time != VLC_TICK_INVALID {
                    self.pcr_sent = true;
                    self.pending_events.push(AsfDemuxEvent::SetPcr(self.time));
                }
                if let Some(es_id) = tk.es_id {
                    self.pending_events.push(AsfDemuxEvent::SendFrame {
                        track_id: es_id,
                        frame,
                    });
                }
            }
        }

        tracks_have_data
    }

    /// Execute one iteration of the demux loop (`Demux`).
    ///
    /// `read_packet` reads/parses the next ASF packet into the demuxer (`Ok(true)` if
    /// a packet was processed, `Ok(false)` on end of data section).
    /// `peek_next_header` returns up to 16 bytes at the stream head when EOS is reached
    /// to detect chained ASF files.
    pub fn demux_step(
        &mut self,
        mut read_packet: impl FnMut(&mut Self) -> VlcResult<bool>,
        mut peek_next_header: impl FnMut() -> Option<[u8; 16]>,
    ) -> VlcResult<AsfDemuxStatus> {
        for cat_idx in 0..self.access_selected_track.len() {
            let track_num = self.access_selected_track[cat_idx];
            if track_num > 0 {
                if let Some(Some(tk)) = self.tracks.get(usize::from(track_num)) {
                    if let Some(es_id) = tk.es_id {
                        self.pending_events.push(AsfDemuxEvent::SetEsState {
                            track_id: es_id,
                            selected: true,
                        });
                    }
                }
                self.access_selected_track[cat_idx] = 0;
            }
        }

        let preroll = self
            .root
            .as_ref()
            .map_or(0, |r| r.file_properties.preroll);

        while !self.eos
            && (self.sendtime.saturating_sub(self.time).saturating_sub(ASF_DEMUX_CHUNK) < 0
                || self.sendtime.saturating_sub(self.time).saturating_sub(ASF_DEMUX_CHUNK)
                    < preroll)
        {
            match read_packet(self) {
                Ok(true) => {}
                Ok(false) | Err(_) => {
                    self.eos = true;
                    if let Some(peek) = peek_next_header() {
                        self.eof = !asf_check_header(&peek);
                    } else {
                        self.eof = true;
                        for idx in 0..MAX_ASF_TRACKS {
                            let partial = self.tracks[idx]
                                .as_mut()
                                .and_then(|tk| tk.info.partial_frame.take());
                            if let Some(frame) = partial {
                                self.packet_enqueue(idx as u8, frame);
                            }
                        }
                    }
                }
            }

            if self.time == VLC_TICK_INVALID {
                self.time = self.sendtime;
            }
        }

        let delta = self
            .sendtime
            .saturating_sub(self.time)
            .saturating_sub(ASF_DEMUX_CHUNK);
        if self.eos || (delta >= 0 && delta >= preroll) {
            let has_data = self.block_dequeue(self.time.saturating_add(ASF_DEMUX_CHUNK));

            if self.time != VLC_TICK_INVALID {
                self.time = self.time.saturating_add(ASF_DEMUX_CHUNK);
                self.pcr_sent = true;
                self.pending_events.push(AsfDemuxEvent::SetPcr(self.time));
            }

            if !has_data && self.eos {
                if self.time != VLC_TICK_INVALID {
                    self.pending_events.push(AsfDemuxEvent::SetPcr(self.time));
                }
                if !self.eof {
                    self.demux_end();
                    self.pending_events.push(AsfDemuxEvent::ResetPcr);
                    return Ok(AsfDemuxStatus::Success);
                } else {
                    return Ok(AsfDemuxStatus::Eof);
                }
            }
        }

        Ok(AsfDemuxStatus::Success)
    }

    /// Flush all track queues (`FlushQueues`).
    pub fn flush_queues(&mut self) {
        for tk in self.tracks.iter_mut().flatten() {
            tk.flush_queue();
        }
    }

    /// Tear down all parsed state and ES registrations (`DemuxEnd` / `Close`).
    pub fn demux_end(&mut self) {
        self.root = None;
        self.meta = VlcMeta::new();
        self.seekpoints.clear();
        self.flush_queues();

        for slot in self.tracks.iter_mut() {
            if let Some(tk) = slot.take() {
                if let Some(es_id) = tk.es_id {
                    self.pending_events
                        .push(AsfDemuxEvent::DelEs { track_id: es_id });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_root() -> AsfRoot {
        // WAVEFORMATEX for WMA2: tag=0x0161, 2ch, 44100Hz, 16000 B/s (128kbps), align=2976, bps=16
        let mut wave = Vec::new();
        wave.extend_from_slice(&0x0161u16.to_le_bytes());
        wave.extend_from_slice(&2u16.to_le_bytes());
        wave.extend_from_slice(&44_100u32.to_le_bytes());
        wave.extend_from_slice(&16_000u32.to_le_bytes());
        wave.extend_from_slice(&2976u16.to_le_bytes());
        wave.extend_from_slice(&16u16.to_le_bytes());
        wave.extend_from_slice(&4u16.to_le_bytes()); // cbSize
        wave.extend_from_slice(&[0x10, 0x20, 0x30, 0x40]);

        // Video type-specific data: 11-byte ASF header + 40-byte BITMAPINFOHEADER
        let mut video_ts = vec![0u8; 11 + 40];
        let bmih = &mut video_ts[11..];
        bmih[0..4].copy_from_slice(&40u32.to_le_bytes()); // biSize
        bmih[4..8].copy_from_slice(&1280u32.to_le_bytes()); // width
        bmih[8..12].copy_from_slice(&720u32.to_le_bytes()); // height
        bmih[16..20].copy_from_slice(b"WMV3");

        AsfRoot {
            file_properties: AsfFileProperties {
                data_packets_count: 100,
                play_duration: msftime_from_sec(20), // 20s
                preroll: vlc_tick_from_sec(2),       // 2s preroll -> net 18s
                flags: ASF_FILE_PROPERTIES_SEEKABLE,
                min_data_packet_size: 1024,
                max_data_packet_size: 1024,
                ..Default::default()
            },
            data: AsfDataObject {
                object_pos: 100,
                object_size: 50 + 100 * 1024,
                total_data_packets: 100,
            },
            streams: vec![
                AsfStreamProperties {
                    stream_type: ASF_OBJECT_STREAM_TYPE_AUDIO,
                    stream_number: 1,
                    type_specific_data: wave,
                    ..Default::default()
                },
                AsfStreamProperties {
                    stream_type: ASF_OBJECT_STREAM_TYPE_VIDEO,
                    stream_number: 2,
                    type_specific_data: video_ts,
                    ..Default::default()
                },
            ],
            extended_streams: vec![AsfExtendedStreamProperties {
                stream_number: 2,
                language_index: 0,
                average_time_per_frame: 333_333, // ~30 fps
                ..Default::default()
            }],
            simple_index: Some(AsfSimpleIndex {
                index_entry_time_interval: 10_000_000, // 1s
                entries: vec![
                    AsfIndexEntry {
                        packet_number: 0,
                        packet_count: 1,
                    },
                    AsfIndexEntry {
                        packet_number: 10,
                        packet_count: 1,
                    },
                    AsfIndexEntry {
                        packet_number: 25,
                        packet_count: 1,
                    },
                ],
                ..Default::default()
            }),
            timecode_index: Some(AsfTimecodeIndex {
                entries: vec![
                    AsfTimecodeEntry {
                        packet_number: 0,
                        timecode_ms: 0,
                    },
                    AsfTimecodeEntry {
                        packet_number: 0,
                        timecode_ms: 0,
                    },
                    AsfTimecodeEntry {
                        packet_number: 10,
                        timecode_ms: 3_665_000, // 1:01:05
                    },
                ],
                ..Default::default()
            }),
            languages: vec!["en-US".into()],
            metadata: vec![
                AsfMetadataRecord {
                    stream: 2,
                    name: "AspectRatioX".into(),
                    val: 16,
                    ..Default::default()
                },
                AsfMetadataRecord {
                    stream: 2,
                    name: "AspectRatioY".into(),
                    val: 9,
                    ..Default::default()
                },
            ],
            content_description: Some(AsfContentDescription {
                title: Some("Sample Title".into()),
                artist: Some("Sample Artist".into()),
                ..Default::default()
            }),
            extended_content_description: Some(AsfExtendedContentDescription {
                entries: vec![
                    ("WM/AlbumTitle".into(), "Sample Album".into()),
                    ("{GUID-KEY}".into(), "ignored".into()),
                    ("CustomTag".into(), "CustomVal".into()),
                ],
            }),
            ..Default::default()
        }
    }

    #[test]
    fn header_guid_and_time_conversions() {
        let hdr_bytes = ASF_OBJECT_HEADER_GUID.to_le_bytes();
        assert!(asf_check_header(&hdr_bytes));
        assert!(!asf_check_header(&[0u8; 16]));
        assert!(!asf_check_header(&hdr_bytes[..15]));

        let ticks = vlc_tick_from_msftime(msftime_from_sec(3));
        assert_eq!(ticks, vlc_tick_from_sec(3));
        assert_eq!(msftime_from_vlc_tick(VLC_TICK_INVALID), 0);
    }

    #[test]
    fn init_parses_streams_meta_seekpoints_and_duration() {
        let mut demux = AsfDemuxer::new();
        let root = sample_root();
        let stream_size = root.data.object_pos + root.data.object_size;

        demux
            .demux_init(root, "file:///test.wmv", stream_size, true, |_| Some(true))
            .expect("demux_init succeeds");

        assert_eq!(demux.length, vlc_tick_from_sec(18));
        assert_eq!(demux.meta.get("title"), Some("Sample Title"));
        assert_eq!(demux.meta.get("album"), Some("Sample Album"));
        assert_eq!(demux.meta.get("CustomTag"), Some("CustomVal"));
        assert_eq!(demux.meta.get("{GUID-KEY}"), None);

        assert_eq!(demux.seekpoints.len(), 1);
        assert_eq!(demux.seekpoints[0].name, "1:01:05");
        assert_eq!(demux.seekpoints[0].time_offset, vlc_tick_from_ms(3_665_000));

        let v_fmt = demux.tracks[2]
            .as_ref()
            .and_then(|t| t.fmt.as_ref())
            .expect("video format");
        assert_eq!(v_fmt.codec, VlcFourcc::from_bytes(*b"WMV3"));
        assert_eq!(v_fmt.video.width, 1280);
        assert_eq!(v_fmt.video.height, 720);
        assert_eq!(v_fmt.video.sar_num, 16);
        assert_eq!(v_fmt.video.sar_den, 9);
        assert_eq!(v_fmt.language.as_deref(), Some("en"));
    }

    #[test]
    fn rejects_drm_protected_streams() {
        let mut root = sample_root();
        root.has_content_encryption = true;
        let mut demux = AsfDemuxer::new();
        let err = demux
            .demux_init(root, "file:///drm.wmv", 200_000, true, |_| Some(true))
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn seek_index_and_packet_dequeue_state_machine() {
        let mut demux = AsfDemuxer::new();
        let root = sample_root();
        let stream_size = root.data.object_pos + root.data.object_size;
        demux
            .demux_init(root, "file:///test.wmv", stream_size, true, |_| Some(true))
            .unwrap();
        demux.pending_events.clear();

        // Seek to 4s -> minus 2s preroll = 2s -> entry[2] (packet 25) -> 150 + 25*1024
        let res = demux
            .control(AsfControlQuery::SetTime(vlc_tick_from_sec(4)))
            .unwrap();
        assert_eq!(res, AsfControlResult::SeekOffset(150 + 25 * 1024));

        // Enqueue two frames on audio track 1 and dequeue up to 500ms
        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.dts = vlc_tick_from_ms(200);
        let mut f2 = VlcFrame::new(vec![4, 5, 6]);
        f2.dts = vlc_tick_from_ms(900);

        demux.packet_enqueue(1, f1);
        demux.packet_enqueue(1, f2);
        demux.time = VLC_TICK_0;
        let had_data = demux.block_dequeue(vlc_tick_from_ms(500));
        assert!(had_data);
        assert_eq!(demux.tracks[1].as_ref().unwrap().queue.len(), 1);
    }
}
