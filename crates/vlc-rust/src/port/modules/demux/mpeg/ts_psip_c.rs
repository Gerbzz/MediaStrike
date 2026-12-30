//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psip.c`
//! (with accompanying ATSC PSIP definitions from `modules/demux/mpeg/ts_psip.h`,
//! `modules/demux/mpeg/ts_psip_dvbpsi_fixes.c`, `modules/codec/atsc_a65.h`,
//! and `modules/codec/scte18.h`).
//!
//! Original C source:
//!   Copyright (C) 2016 - VideoLAN Authors
//!   Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).
//!
//! This module implements ATSC A/65 PSIP (Program and System Information Protocol)
//! handling for the MPEG-2 Transport Stream demuxer: STT time synchronization,
//! MGT table-to-PID routing, TVCT/CVCT virtual channel metadata, EIT/ETT EPG event
//! assembly, ETM ID mapping, and SCTE-18 EAS subdecoder attachment.

#![allow(dead_code)]

use std::collections::BTreeMap;

#[allow(unused_imports)]
use crate::prelude::*;

// ============================================================================
// ATSC A/65 & SCTE-18 Constants (`ts_psip.h`, `atsc_a65.h`, `scte18.h`)
// ============================================================================

/// Maximum EIT/ETT depth minus one (`ATSC_EIT_MAX_DEPTH_MIN1`, 4 x 3-hour tables).
pub const ATSC_EIT_MAX_DEPTH_MIN1: u16 = 3;

pub const ATSC_TABLE_TYPE_TVCT: u16 = 0x0000;
pub const ATSC_TABLE_TYPE_TVCT_NEXT: u16 = 0x0001;
pub const ATSC_TABLE_TYPE_CVCT: u16 = 0x0002;
pub const ATSC_TABLE_TYPE_CVCT_NEXT: u16 = 0x0003;
pub const ATSC_TABLE_TYPE_ETT: u16 = 0x0004;
pub const ATSC_TABLE_TYPE_DCCSCT: u16 = 0x0005;
pub const ATSC_TABLE_TYPE_EIT_0: u16 = 0x0100;
pub const ATSC_TABLE_TYPE_EIT_127: u16 = 0x017F;
pub const ATSC_TABLE_TYPE_ETT_0: u16 = 0x0200;
pub const ATSC_TABLE_TYPE_ETT_127: u16 = 0x027F;
pub const ATSC_TABLE_TYPE_RTT_1: u16 = 0x0301;
pub const ATSC_TABLE_TYPE_RTT_255: u16 = 0x03FF;
pub const ATSC_TABLE_TYPE_DCCT_00: u16 = 0x1400;
pub const ATSC_TABLE_TYPE_DCCT_FF: u16 = 0x14FF;

pub const ATSC_BASE_PID: u16 = 0x1FFB;
pub const ATSC_MGT_TABLE_ID: u8 = 0xC7;
pub const ATSC_TVCT_TABLE_ID: u8 = 0xC8;
pub const ATSC_CVCT_TABLE_ID: u8 = 0xC9;
pub const ATSC_RRT_TABLE_ID: u8 = 0xCA;
pub const ATSC_EIT_TABLE_ID: u8 = 0xCB;
pub const ATSC_ETT_TABLE_ID: u8 = 0xCC;
pub const ATSC_STT_TABLE_ID: u8 = 0xCD;

pub const ATSC_DESCRIPTOR_CONTENT_ADVISORY: u8 = 0x87;
pub const ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME: u8 = 0xA0;

pub const SCTE18_SI_BASE_PID: u16 = 0x1FFB;
pub const SCTE18_TABLE_ID: u8 = 0xD8;

/// Offset in seconds between Unix epoch (1970-01-01) and GPS epoch (1980-01-06).
pub const GPS_UTC_EPOCH_OFFSET: i64 = 315_964_800;

/// ATSC A/53 service type names (`rgpsz_ATSC_A53_service_types`).
pub const ATSC_A53_SERVICE_TYPES: [&str; 5] = [
    "Analog Television",
    "ATSC Digital Television",
    "ATSC Audio",
    "ATSC Data Only Service",
    "ATSC Software Download Service",
];

// ============================================================================
// Small Helpers (`grab_notempty`, `toETMId`, `fromETMId`, `ATSC_A53_get_service_type`)
// ============================================================================

/// Takes ownership of an `Option<String>` if it is `Some` and non-empty (`grab_notempty`).
#[inline]
pub fn grab_notempty(slot: &mut Option<String>) -> Option<String> {
    match slot {
        Some(s) if !s.is_empty() => slot.take(),
        _ => None,
    }
}

/// Builds an ATSC Event ETM identifier from `(vchannel, event_id)` (`toETMId`).
#[inline]
pub const fn to_etm_id(vchannel: u16, event_id: u16) -> u32 {
    ((vchannel as u32) << 16) | ((event_id as u32) << 2) | 0x02
}

/// Extracts `(vchannel, event_id)` from an ATSC ETM identifier (`fromETMId`).
#[inline]
pub const fn from_etm_id(etm_id: u32) -> (u16, u16) {
    let vchannel = (etm_id >> 16) as u16;
    let event_id = ((etm_id & 0xFFFF) >> 2) as u16;
    (vchannel, event_id)
}

/// Returns the human-readable ATSC A/53 service type label (`ATSC_A53_get_service_type`).
#[inline]
pub fn atsc_a53_get_service_type(service_type: u8) -> Option<&'static str> {
    if service_type == 0 || service_type > 5 {
        None
    } else {
        Some(ATSC_A53_SERVICE_TYPES[(service_type - 1) as usize])
    }
}

/// Converts ATSC GPS seconds since 1980-01-06 to Unix epoch seconds (`atsc_a65_GPSTimeToEpoch`).
#[inline]
pub const fn atsc_a65_gps_time_to_epoch(seconds: u32, gps_utc_offset: u8) -> i64 {
    (seconds as i64) + GPS_UTC_EPOCH_OFFSET - (gps_utc_offset as i64)
}

// ============================================================================
// ATSC A/65 String Decoding (`atsc_a65_handle_t`)
// ============================================================================

const ATSC_A65_COMPRESSION_NONE: u8 = 0x00;
const ATSC_A65_MODE_UNICODE_RANGE_END: u8 = 0x33;

const ATSC_A65_MODE_RESERVED_RANGES: [(u8, u8); 6] = [
    (0x07, 0x08),
    (0x11, 0x1F),
    (0x28, 0x2F),
    (0x34, 0x3D),
    (0x42, 0x47),
    (0x49, 0xDF),
];

/// ATSC A/65 multiple-string and UTF-16BE decoding handle (`atsc_a65_handle_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AtscA65Handle {
    pub lang: Option<[u8; 3]>,
}

impl AtscA65Handle {
    /// Creates a new A/65 string decoder handle (`atsc_a65_handle_New`).
    pub fn new(lang: Option<&str>) -> Self {
        let parsed_lang = lang.and_then(|s| {
            let b = s.as_bytes();
            if b.len() >= 3 {
                Some([b[0], b[1], b[2]])
            } else {
                None
            }
        });
        Self { lang: parsed_lang }
    }

    /// Decodes an ATSC A/65 `multiple_string_structure()` (`atsc_a65_Decode_multiple_string`).
    pub fn decode_multiple_string(&self, data: &[u8]) -> Option<String> {
        if data.is_empty() {
            return None;
        }
        let nb_strings = data[0];
        let mut rest = &data[1..];
        let mut out = String::new();
        let mut has_output = false;

        for _ in 0..nb_strings {
            if rest.len() < 4 {
                return None;
            }
            let lang_code = &rest[0..3];
            let mut skip = match self.lang {
                Some(ref target) => lang_code != target,
                None => false,
            };
            let nb_segments = rest[3];
            rest = &rest[4..];

            for _ in 0..nb_segments {
                if rest.len() < 3 {
                    return None;
                }
                let compression = rest[0];
                let mode = rest[1];
                let bytes_len = rest[2] as usize;
                rest = &rest[3..];
                if rest.len() < bytes_len {
                    return None;
                }
                let seg_bytes = &rest[..bytes_len];
                rest = &rest[bytes_len..];

                if compression != ATSC_A65_COMPRESSION_NONE {
                    skip = true;
                }

                if !skip && Self::decode_encoding_set(seg_bytes, mode, &mut out) {
                    has_output = true;
                }
            }
        }

        if has_output { Some(out) } else { None }
    }

    /// Decodes an uncompressed UTF-16BE string such as VCT `short_name`
    /// (`atsc_a65_Decode_simple_UTF16_string`).
    pub fn decode_simple_utf16_string(&self, data: &[u8]) -> Option<String> {
        if data.is_empty() {
            return None;
        }
        let pairs = data.len() / 2;
        if pairs == 0 {
            return None;
        }
        let units = data[..pairs * 2]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]));
        let mut decoded = String::with_capacity(pairs);
        for res in char::decode_utf16(units) {
            match res {
                Ok('\0') => break,
                Ok(ch) => decoded.push(ch),
                Err(_) => return None,
            }
        }
        Some(decoded)
    }

    fn decode_encoding_set(src: &[u8], mode: u8, dst: &mut String) -> bool {
        if src.is_empty() {
            return false;
        }
        for &(start, end) in &ATSC_A65_MODE_RESERVED_RANGES {
            if mode >= start && mode <= end {
                return false;
            }
        }
        if mode <= ATSC_A65_MODE_UNICODE_RANGE_END {
            let units = src.iter().map(|&b| u16::from_be_bytes([mode, b]));
            for res in char::decode_utf16(units) {
                match res {
                    Ok(ch) => dst.push(ch),
                    Err(_) => return false,
                }
            }
            true
        } else {
            false
        }
    }
}

// ============================================================================
// PSIP Table & Descriptor Types (mirroring `dvbpsi` + `vlc_epg`)
// ============================================================================

/// Raw PSIP descriptor (`dvbpsi_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsipDescriptor {
    pub tag: u8,
    pub data: Vec<u8>,
}

/// MGT table entry (`dvbpsi_atsc_mgt_table_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscMgtTable {
    pub table_type: u16,
    pub table_type_pid: u16,
    pub table_type_version: u8,
    pub number_bytes: u32,
    pub descriptors: Vec<PsipDescriptor>,
}

/// Master Guide Table (`dvbpsi_atsc_mgt_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscMgt {
    pub version: u8,
    pub current_next: bool,
    pub tables: Vec<AtscMgtTable>,
}

/// System Time Table (`dvbpsi_atsc_stt_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscStt {
    pub table_id: u8,
    pub version: u8,
    pub current_next: bool,
    pub system_time: u32,
    pub gps_utc_offset: u8,
    pub daylight_savings: u16,
}

/// Virtual Channel Table entry (`dvbpsi_atsc_vct_channel_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscVctChannel {
    pub short_name: [u8; 14],
    pub major_channel_number: u16,
    pub minor_channel_number: u16,
    pub modulation_mode: u8,
    pub carrier_frequency: u32,
    pub channel_tsid: u16,
    pub program_number: u16,
    pub etm_location: u8,
    pub access_controlled: bool,
    pub hidden: bool,
    pub service_type: u8,
    pub source_id: u16,
    pub descriptors: Vec<PsipDescriptor>,
}

/// Virtual Channel Table (`dvbpsi_atsc_vct_t`, TVCT or CVCT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscVct {
    pub table_id: u8,
    pub transport_stream_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub cable_vct: bool,
    pub channels: Vec<AtscVctChannel>,
}

/// Event Information Table event (`dvbpsi_atsc_eit_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscEitEvent {
    pub event_id: u16,
    pub start_time: u32,
    pub etm_location: u8,
    pub length_seconds: u32,
    pub title: Vec<u8>,
    pub descriptors: Vec<PsipDescriptor>,
}

/// Event Information Table (`dvbpsi_atsc_eit_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscEit {
    pub source_id: u16,
    pub version: u8,
    pub current_next: bool,
    pub events: Vec<AtscEitEvent>,
}

/// Extended Text Table (`dvbpsi_atsc_ett_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtscEtt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub protocol_version: u8,
    pub etm_id: u32,
    pub etm_data: Vec<u8>,
    pub current_next: bool,
}

/// Raw PSI section input (`dvbpsi_psi_section_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsipSection {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub payload: Vec<u8>,
}

/// EPG Event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgEvent {
    pub id: u16,
    pub start: i64,
    pub duration: u32,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
}

impl VlcEpgEvent {
    /// Creates a new EPG event (`vlc_epg_event_New`).
    pub fn new(id: u16, start: i64, duration: u32) -> Self {
        Self {
            id,
            start,
            duration,
            name: None,
            short_description: None,
            description: None,
        }
    }
}

/// EPG Table (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpg {
    pub id: u16,
    pub source_id: u16,
    pub present: bool,
    pub current_start: Option<i64>,
    pub events: Vec<VlcEpgEvent>,
}

impl VlcEpg {
    /// Creates a new EPG table (`vlc_epg_New`).
    pub fn new(id: u16, source_id: u16) -> Self {
        Self {
            id,
            source_id,
            present: false,
            current_start: None,
            events: Vec::new(),
        }
    }

    /// Adds an event to the EPG table (`vlc_epg_AddEvent`).
    pub fn add_event(&mut self, event: VlcEpgEvent) -> i64 {
        let start = event.start;
        self.events.push(event);
        start
    }

    /// Sets the current event by start timestamp (`vlc_epg_SetCurrent`).
    pub fn set_current(&mut self, start_time: i64) {
        if self.events.iter().any(|e| e.start == start_time) {
            self.current_start = Some(start_time);
        }
    }

    /// Returns the currently active event, if set.
    pub fn current_event(&self) -> Option<&VlcEpgEvent> {
        let start = self.current_start?;
        self.events.iter().find(|e| e.start == start)
    }
}

// ============================================================================
// Raw Section Decoders (`ts_psip_dvbpsi_fixes.c`)
// ============================================================================

/// Decodes a raw STT PSI section (`DVBPlague_STT_Decode`).
pub fn decode_stt_section(section: &PsipSection) -> Option<AtscStt> {
    if section.payload.len() < 8 {
        return None;
    }
    Some(AtscStt {
        table_id: ATSC_STT_TABLE_ID,
        version: 0x00,
        current_next: true,
        system_time: u32::from_be_bytes([
            section.payload[1],
            section.payload[2],
            section.payload[3],
            section.payload[4],
        ]),
        gps_utc_offset: section.payload[5],
        daylight_savings: u16::from_be_bytes([section.payload[6], section.payload[7]]),
    })
}

/// Decodes a raw ETT PSI section (`DVBPlague_ETT_Decode`).
pub fn decode_ett_section(section: &PsipSection) -> Option<AtscEtt> {
    if section.payload.len() < 6 || section.payload[0] != 0x00 {
        return None;
    }
    let etm_id = u32::from_be_bytes([
        section.payload[1],
        section.payload[2],
        section.payload[3],
        section.payload[4],
    ]);
    Some(AtscEtt {
        table_id: ATSC_ETT_TABLE_ID,
        extension: section.extension,
        version: section.version,
        protocol_version: 0x00,
        etm_id,
        etm_data: section.payload[5..].to_vec(),
        current_next: true,
    })
}

// ============================================================================
// Per-PID PSIP Context (`ts_psip_context_t`)
// ============================================================================

/// Active subdecoder registration `(table_id, extension)`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct PsipSubdecoder {
    pub table_id: u8,
    pub extension: u16,
    pub raw_fixed: bool,
}

/// Per-PID PSIP decoder context (`ts_psip_context_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsipContext {
    pub version: i32,
    pub mgt: Option<AtscMgt>,
    pub stt: Option<AtscStt>,
    pub vct: Option<AtscVct>,
    pub a65: Option<AtscA65Handle>,
    /// Only used by EIT/ETT PIDs (`ATSC_TABLE_TYPE_EIT_*` / `ATSC_TABLE_TYPE_ETT_*`).
    pub table_type: u16,
    /// For ETT PID: ordered by `etm_id` ascending for binary search.
    pub etts: Vec<AtscEtt>,
    /// For EIT PID: keyed/updated per `source_id`.
    pub eits: Vec<AtscEit>,
    pub demux_attached: bool,
    pub subdecoders: Vec<PsipSubdecoder>,
}

impl Default for TsPsipContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TsPsipContext {
    /// Allocates and initializes a new PSIP context (`ts_psip_context_New`).
    pub fn new() -> Self {
        Self {
            version: -1,
            mgt: None,
            stt: None,
            vct: None,
            a65: None,
            table_type: 0,
            etts: Vec::new(),
            eits: Vec::new(),
            demux_attached: false,
            subdecoders: Vec::new(),
        }
    }

    /// Ensures the base demux dispatcher is attached (`ATSC_Ready_SubDecoders`).
    pub fn ready_subdecoders(&mut self) -> bool {
        self.demux_attached = true;
        true
    }

    /// Detaches all subdecoders and base demux (`ATSC_Detach_Dvbpsi_Decoders`).
    pub fn detach_decoders(&mut self) {
        if self.demux_attached {
            self.subdecoders.clear();
            self.demux_attached = false;
        }
    }

    /// Checks whether a subdecoder `(table_id, extension)` is already attached.
    pub fn has_subdecoder(&self, table_id: u8, extension: u16) -> bool {
        self.subdecoders
            .iter()
            .any(|s| s.table_id == table_id && s.extension == extension)
    }

    /// Attaches a subdecoder if not already present (`ATSC_ATTACH` / `ATSC_ATTACH_WITH_FIXED_DECODER`).
    pub fn attach_subdecoder(&mut self, table_id: u8, extension: u16, raw_fixed: bool) -> bool {
        if !self.ready_subdecoders() {
            return false;
        }
        if !self.has_subdecoder(table_id, extension) {
            self.subdecoders.push(PsipSubdecoder {
                table_id,
                extension,
                raw_fixed,
            });
        }
        true
    }

    /// Detaches a specific subdecoder `(table_id, extension)`.
    pub fn detach_subdecoder(&mut self, table_id: u8, extension: u16) -> bool {
        let before = self.subdecoders.len();
        self.subdecoders
            .retain(|s| !(s.table_id == table_id && s.extension == extension));
        self.subdecoders.len() != before
    }

    /// Attaches the base STT raw decoder (`ATSC_Attach_Dvbpsi_Base_Decoders`).
    pub fn attach_base_decoders(&mut self) -> bool {
        if !self.attach_subdecoder(ATSC_STT_TABLE_ID, 0x00, true) {
            self.detach_decoders();
            return false;
        }
        true
    }

    /// Finds an ETT matching `etm_id` and `version` using binary search (`ATSC_ETTFindByETMId`).
    pub fn ett_find_by_etm_id(&self, etm_id: u32, version: u8) -> Option<&AtscEtt> {
        let idx = self.etts.binary_search_by_key(&etm_id, |e| e.etm_id).ok()?;
        let ett = &self.etts[idx];
        if ett.version == version {
            Some(ett)
        } else {
            None
        }
    }

    /// Finds an EIT event matching `etm_id` and `version` (`ATSC_EventFindByETMId`).
    pub fn event_find_by_etm_id(&self, etm_id: u32, version: u8) -> Option<&AtscEitEvent> {
        let (vchannel_id, event_id) = from_etm_id(etm_id);
        for eit in &self.eits {
            if eit.version != version || eit.source_id != vchannel_id {
                continue;
            }
            for evt in &eit.events {
                if evt.event_id == event_id {
                    return Some(evt);
                }
            }
        }
        None
    }

    /// Inserts or replaces an EIT for the same `source_id` (`ATSC_EITInsert`).
    pub fn eit_insert(&mut self, eit: AtscEit) {
        if let Some(slot) = self.eits.iter_mut().find(|e| e.source_id == eit.source_id) {
            *slot = eit;
        } else {
            self.eits.push(eit);
        }
    }

    /// Removes stale ETT entries for `channel` whose version differs from `version`
    /// (`ATSC_CleanETTByChannelVersion`).
    pub fn clean_ett_by_channel_version(&mut self, channel: u16, version: u8) {
        let mut i = 0;
        while i < self.etts.len() {
            let cur_chan = (self.etts[i].etm_id >> 16) as u16;
            if channel < cur_chan {
                break; // `etts` is kept sorted by `etm_id`
            }
            if cur_chan == channel && self.etts[i].version != version {
                self.etts.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Inserts or updates an ETT keeping `etts` sorted by `etm_id` (`ATSC_InsertETTOrdered`).
    pub fn insert_ett_ordered(&mut self, ett: AtscEtt) {
        match self.etts.binary_search_by_key(&ett.etm_id, |e| e.etm_id) {
            Ok(idx) => self.etts[idx] = ett,
            Err(idx) => self.etts.insert(idx, ett),
        }
    }
}

// ============================================================================
// Pure PSIP Helpers (`ATSC_GetSiblingxTTPID`, VCT lookup, EPG event builder)
// ============================================================================

/// Resolves the sibling EIT/ETT PID from the MGT for an ETT/EIT `table_type`
/// (`ATSC_GetSiblingxTTPID`).
pub fn atsc_get_sibling_xtt_pid(mgt: &AtscMgt, table_type: u16) -> Option<u16> {
    if table_type == 0 {
        return None;
    }
    let lookup = if table_type >= ATSC_TABLE_TYPE_ETT_0 {
        table_type
            .wrapping_sub(ATSC_TABLE_TYPE_ETT_0)
            .wrapping_add(ATSC_TABLE_TYPE_EIT_0)
    } else {
        table_type
            .wrapping_sub(ATSC_TABLE_TYPE_EIT_0)
            .wrapping_add(ATSC_TABLE_TYPE_ETT_0)
    };

    mgt.tables
        .iter()
        .find(|t| t.table_type == lookup)
        .map(|t| t.table_type_pid)
}

/// Translates an ATSC virtual channel `source_id` to an MPEG program number
/// (`ATSC_TranslateVChannelToProgram`).
pub fn atsc_translate_vchannel_to_program(vct: &AtscVct, channel_source_id: u16) -> Option<u16> {
    vct.channels
        .iter()
        .find(|c| c.source_id == channel_source_id)
        .map(|c| c.program_number)
}

/// Decodes a Content Advisory descriptor (`ATSC_DESCRIPTOR_CONTENT_ADVISORY`)
/// into a short description string.
pub fn decode_content_advisory_description(a65: &AtscA65Handle, data: &[u8]) -> Option<String> {
    if data.len() < 4 {
        return None;
    }
    let ratings_count = data[0] & 0x3F;
    let mut rest = &data[1..];
    let mut short_desc: Option<String> = None;

    for _ in 0..ratings_count {
        if rest.len() <= 3 {
            break;
        }
        let rated_dimensions = rest[1] as usize;
        let header_len = 3 + 2 * rated_dimensions;
        if header_len > rest.len() {
            break;
        }
        let desclen = rest[2 + 2 * rated_dimensions] as usize;
        rest = &rest[header_len..];
        if desclen > rest.len() {
            break;
        }
        short_desc = a65.decode_multiple_string(&rest[..desclen]);
        if short_desc.is_some() {
            break;
        }
        rest = &rest[desclen..];
    }

    short_desc
}

/// Creates a `VlcEpgEvent` from an EIT event and optional matching ETT
/// (`ATSC_CreateVLCEPGEvent`).
pub fn atsc_create_vlc_epg_event(
    basectx: &TsPsipContext,
    evt: &AtscEitEvent,
    ett: Option<&AtscEtt>,
) -> Option<VlcEpgEvent> {
    let stt = basectx.stt.as_ref()?;
    let a65 = basectx.a65.as_ref()?;

    let mut title = a65.decode_multiple_string(&evt.title);
    let mut shortdesc_text: Option<String> = None;

    let start = atsc_a65_gps_time_to_epoch(evt.start_time, stt.gps_utc_offset);

    for dr in &evt.descriptors {
        if dr.tag == ATSC_DESCRIPTOR_CONTENT_ADVISORY {
            if let Some(desc) = decode_content_advisory_description(a65, &dr.data) {
                shortdesc_text = Some(desc);
            }
        }
    }

    let mut longdesc_text = ett.and_then(|e| a65.decode_multiple_string(&e.etm_data));

    if start != VLC_TICK_INVALID {
        if let Some(non_empty_title) = grab_notempty(&mut title) {
            let mut epgevt = VlcEpgEvent::new(evt.event_id, start, evt.length_seconds);
            epgevt.name = Some(non_empty_title);
            epgevt.short_description = grab_notempty(&mut shortdesc_text);
            epgevt.description = grab_notempty(&mut longdesc_text);
            return Some(epgevt);
        }
    }

    None
}

/// Creates and appends an EPG event to `epg`, returning its start timestamp on success
/// (`ATSC_AddVLCEPGEvent`).
pub fn atsc_add_vlc_epg_event(
    basectx: &TsPsipContext,
    event: &AtscEitEvent,
    ett: Option<&AtscEtt>,
    epg: &mut VlcEpg,
) -> Option<i64> {
    let evt = atsc_create_vlc_epg_event(basectx, event, ett)?;
    Some(epg.add_event(evt))
}

// ============================================================================
// Demux Output Actions & Orchestrator (`ATSC_*_Callback`)
// ============================================================================

/// Side-effect outputs produced by PSIP table processing (mirroring `es_out_Control`
/// and PID management calls in `ts_psip.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PsipOutEvent {
    SetGroupMeta {
        program_number: u16,
        meta: VlcMeta,
    },
    SetGroupEpg {
        program_number: u16,
        epg: VlcEpg,
    },
    SetGroupEpgEvent {
        program_number: u16,
        event: VlcEpgEvent,
    },
    SetEpgTime {
        network_time: i64,
    },
    PidReserved {
        pid: u16,
        table_type: u16,
    },
    PidReleased {
        pid: u16,
    },
    AttachEas {
        pid: u16,
        table_id: u8,
    },
    Warning(String),
}

/// PMT EIT tracking fields (`p_pmt->eit`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PmtEitInfo {
    pub event_start: i64,
    pub event_length: u32,
}

/// Full PSIP state machine orchestrating `ATSC_BASE_PID` and child EIT/ETT PIDs.
#[derive(Debug, Clone, Default)]
pub struct TsPsipDemux {
    /// Transport stream ID from PAT (`GetPID(p_sys, 0)->u.p_pat->i_ts_id`).
    pub pat_ts_id: u16,
    /// PSIP contexts indexed by PID (`ATSC_BASE_PID` and reserved EIT/ETT PIDs).
    pub pids: BTreeMap<u16, TsPsipContext>,
    /// Child EIT/ETT PIDs reserved by the active MGT (`p_mgtpsip->eit`).
    pub child_pids: Vec<u16>,
    /// Network time derived from STT (`p_sys->i_network_time`).
    pub network_time: Option<i64>,
    /// Per-program PMT EIT current event state.
    pub pmt_eit: BTreeMap<u16, PmtEitInfo>,
    /// Emitted actions for the caller/es_out layer.
    pub events: Vec<PsipOutEvent>,
}

impl TsPsipDemux {
    /// Creates a new PSIP demux state with `ATSC_BASE_PID` initialized and STT attached.
    pub fn new(pat_ts_id: u16) -> Self {
        let mut base_ctx = TsPsipContext::new();
        let _ = base_ctx.attach_base_decoders();
        let mut pids = BTreeMap::new();
        pids.insert(ATSC_BASE_PID, base_ctx);
        Self {
            pat_ts_id,
            pids,
            child_pids: Vec::new(),
            network_time: None,
            pmt_eit: BTreeMap::new(),
            events: Vec::new(),
        }
    }

    /// Drains all accumulated output events.
    pub fn drain_events(&mut self) -> Vec<PsipOutEvent> {
        std::mem::take(&mut self.events)
    }

    /// Processes a raw STT PSI section on `ATSC_BASE_PID` (`ATSC_STT_RawCallback`).
    pub fn on_stt_section(&mut self, pid: u16, section: &PsipSection) {
        if let Some(stt) = decode_stt_section(section) {
            self.on_stt(pid, stt);
        }
    }

    /// Processes a decoded STT (`ATSC_STT_Callback`).
    pub fn on_stt(&mut self, pid: u16, stt: AtscStt) {
        if pid != ATSC_BASE_PID || !self.pids.contains_key(&pid) {
            return;
        }
        let is_first = {
            let ctx = self.pids.get(&pid).expect("checked above");
            ctx.stt.is_none()
        };

        if is_first {
            let attached = self
                .pids
                .get_mut(&pid)
                .map(|ctx| ctx.attach_subdecoder(ATSC_MGT_TABLE_ID, 0x00, false))
                .unwrap_or(false);
            if !attached {
                if let Some(ctx) = self.pids.get_mut(&pid) {
                    ctx.detach_decoders();
                }
                self.events.push(PsipOutEvent::Warning(format!(
                    "Can't attach MGT decoder to pid {ATSC_BASE_PID}"
                )));
                return;
            }
        }

        let current_time = atsc_a65_gps_time_to_epoch(stt.system_time, stt.gps_utc_offset);
        self.network_time = Some(current_time);
        self.events.push(PsipOutEvent::SetEpgTime {
            network_time: current_time,
        });

        if let Some(ctx) = self.pids.get_mut(&pid) {
            ctx.stt = Some(stt);
        }
    }

    /// Processes a decoded MGT on `ATSC_BASE_PID` (`ATSC_MGT_Callback`).
    pub fn on_mgt(&mut self, pid: u16, mgt: AtscMgt) {
        if pid != ATSC_BASE_PID || !self.pids.contains_key(&pid) {
            return;
        }

        {
            let ctx = self.pids.get(&pid).expect("checked above");
            if (ctx.version != -1 && ctx.version == mgt.version as i32) || !mgt.current_next {
                return;
            }
        }

        let had_prev_version = self.pids.get(&pid).map(|c| c.version != -1).unwrap_or(false);
        if had_prev_version {
            if let Some(ctx) = self.pids.get_mut(&pid) {
                ctx.vct = None;
                ctx.detach_subdecoder(SCTE18_TABLE_ID, 0x00);
            }
            let old_children = std::mem::take(&mut self.child_pids);
            for child_pid in old_children {
                self.pids.remove(&child_pid);
                self.events.push(PsipOutEvent::PidReleased { pid: child_pid });
            }
        }

        let tables = mgt.tables.clone();
        if let Some(ctx) = self.pids.get_mut(&pid) {
            ctx.version = mgt.version as i32;
            ctx.mgt = Some(mgt);
        }

        for tab in &tables {
            if tab.table_type == ATSC_TABLE_TYPE_TVCT || tab.table_type == ATSC_TABLE_TYPE_CVCT {
                let table_id = if tab.table_type == ATSC_TABLE_TYPE_CVCT {
                    ATSC_CVCT_TABLE_ID
                } else {
                    ATSC_TVCT_TABLE_ID
                };
                if let Some(ctx) = self.pids.get_mut(&pid) {
                    ctx.attach_subdecoder(table_id, self.pat_ts_id, false);
                }
            } else if tab.table_type >= ATSC_TABLE_TYPE_EIT_0
                && tab.table_type <= ATSC_TABLE_TYPE_EIT_0 + ATSC_EIT_MAX_DEPTH_MIN1
                && tab.table_type <= ATSC_TABLE_TYPE_EIT_127
                && tab.table_type_pid != ATSC_BASE_PID
            {
                self.reserve_child_pid(tab.table_type_pid, tab.table_type);
            } else if tab.table_type >= ATSC_TABLE_TYPE_ETT_0
                && tab.table_type <= ATSC_TABLE_TYPE_ETT_0 + ATSC_EIT_MAX_DEPTH_MIN1
                && tab.table_type <= ATSC_TABLE_TYPE_ETT_127
                && tab.table_type_pid != ATSC_BASE_PID
            {
                self.reserve_child_pid(tab.table_type_pid, tab.table_type);
            }
        }

        if SCTE18_SI_BASE_PID == ATSC_BASE_PID {
            if let Some(ctx) = self.pids.get_mut(&pid) {
                if ctx.attach_subdecoder(SCTE18_TABLE_ID, 0x00, true) {
                    self.events.push(PsipOutEvent::AttachEas {
                        pid,
                        table_id: SCTE18_TABLE_ID,
                    });
                }
            }
        }
    }

    fn reserve_child_pid(&mut self, child_pid: u16, table_type: u16) {
        let mut child_ctx = TsPsipContext::new();
        child_ctx.table_type = table_type;
        child_ctx.ready_subdecoders();
        self.pids.insert(child_pid, child_ctx);
        if !self.child_pids.contains(&child_pid) {
            self.child_pids.push(child_pid);
        }
        self.events.push(PsipOutEvent::PidReserved {
            pid: child_pid,
            table_type,
        });
    }

    /// Processes a decoded VCT on `ATSC_BASE_PID` (`ATSC_VCT_Callback`).
    pub fn on_vct(&mut self, pid: u16, vct: AtscVct) {
        if pid != ATSC_BASE_PID || !self.pids.contains_key(&pid) {
            return;
        }

        {
            let ctx = self.pids.get_mut(&pid).expect("checked above");
            if ctx.a65.is_none() {
                ctx.a65 = Some(AtscA65Handle::new(None));
            }
            let a65 = ctx.a65.as_ref().expect("just initialized");

            for channel in &vct.channels {
                let mut meta = VlcMeta::new();
                let mut name: Option<String> = None;

                for dr in &channel.descriptors {
                    if dr.tag == ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME {
                        if let Some(decoded) = a65.decode_multiple_string(&dr.data) {
                            name = Some(decoded);
                        }
                    }
                }

                if name.is_none() {
                    name = a65.decode_simple_utf16_string(&channel.short_name);
                }

                if let Some(title) = name {
                    meta.set("Title", title);
                }

                if let Some(service_type) = atsc_a53_get_service_type(channel.service_type) {
                    meta.set("Type", service_type);
                }

                self.events.push(PsipOutEvent::SetGroupMeta {
                    program_number: channel.program_number,
                    meta,
                });
            }

            ctx.vct = Some(vct);
        }
    }

    /// Discovers a new table on a child EIT/ETT PID (`ATSC_NewTable_Callback`).
    pub fn on_new_table(&mut self, pid: u16, table_id: u8, extension: u16) {
        let has_vct = self
            .pids
            .get(&ATSC_BASE_PID)
            .and_then(|c| c.vct.as_ref())
            .is_some();
        if !has_vct {
            return;
        }
        let Some(ctx) = self.pids.get_mut(&pid) else {
            return;
        };
        match table_id {
            ATSC_ETT_TABLE_ID => {
                if !ctx.attach_subdecoder(ATSC_ETT_TABLE_ID, extension, true) {
                    self.events.push(PsipOutEvent::Warning(format!(
                        "Cannot attach ETT decoder source {extension}"
                    )));
                }
            }
            ATSC_EIT_TABLE_ID => {
                if !ctx.attach_subdecoder(ATSC_EIT_TABLE_ID, extension, false) {
                    self.events.push(PsipOutEvent::Warning(format!(
                        "Cannot attach EIT decoder source {extension}"
                    )));
                }
            }
            _ => {}
        }
    }

    /// Processes a decoded EIT on a reserved EIT PID (`ATSC_EIT_Callback`).
    pub fn on_eit(&mut self, eit_pid: u16, eit: AtscEit) {
        if !eit.current_next || !self.pids.contains_key(&eit_pid) {
            return;
        }

        // Ensure A/65 handle exists on base context.
        if let Some(base) = self.pids.get_mut(&ATSC_BASE_PID) {
            if base.a65.is_none() {
                base.a65 = Some(AtscA65Handle::new(None));
            }
        }

        let (program_number, current_time, sibling_ett_pid, table_type, epg_id) = {
            let Some(base) = self.pids.get(&ATSC_BASE_PID) else {
                return;
            };
            let (Some(stt), Some(vct)) = (base.stt.as_ref(), base.vct.as_ref()) else {
                return;
            };
            let Some(prog) = atsc_translate_vchannel_to_program(vct, eit.source_id) else {
                self.events.push(PsipOutEvent::Warning(format!(
                    "Received EIT for unknown channel {}",
                    eit.source_id
                )));
                return;
            };
            let tt = self.pids.get(&eit_pid).map(|c| c.table_type).unwrap_or(0);
            let Some(epg_id) = tt.checked_sub(ATSC_TABLE_TYPE_EIT_0) else {
                return;
            };
            let sibling = base
                .mgt
                .as_ref()
                .and_then(|m| atsc_get_sibling_xtt_pid(m, tt));
            let now = atsc_a65_gps_time_to_epoch(stt.system_time, stt.gps_utc_offset);
            (prog, now, sibling, tt, epg_id)
        };

        let mut epg = VlcEpg::new(epg_id, program_number);
        epg.present = table_type == ATSC_TABLE_TYPE_EIT_0;

        let mut current_event_start_time: Option<i64> = None;
        {
            let base = self.pids.get(&ATSC_BASE_PID).expect("checked above");
            let ett_ctx = sibling_ett_pid.and_then(|p| self.pids.get(&p));

            for evt in &eit.events {
                let ett = ett_ctx.and_then(|ctx| {
                    ctx.ett_find_by_etm_id(to_etm_id(eit.source_id, evt.event_id), eit.version)
                });
                if let Some(start) = atsc_add_vlc_epg_event(base, evt, ett, &mut epg) {
                    if start <= current_time && start + (evt.length_seconds as i64) > current_time {
                        current_event_start_time = Some(start);
                    }
                }
            }
        }

        if epg.present {
            if let Some(cur_start) = current_event_start_time {
                epg.set_current(cur_start);
                if let Some(cur_evt) = epg.current_event() {
                    self.pmt_eit.insert(
                        program_number,
                        PmtEitInfo {
                            event_start: cur_evt.start,
                            event_length: cur_evt.duration,
                        },
                    );
                }
            }
        }

        if !epg.events.is_empty() {
            self.events.push(PsipOutEvent::SetGroupEpg {
                program_number,
                epg,
            });
        }

        if let Some(eit_ctx) = self.pids.get_mut(&eit_pid) {
            eit_ctx.eit_insert(eit);
        }
    }

    /// Processes a raw ETT PSI section (`ATSC_ETT_RawCallback`).
    pub fn on_ett_section(&mut self, ett_pid: u16, section: &PsipSection) {
        if let Some(ett) = decode_ett_section(section) {
            self.on_ett(ett_pid, ett);
        }
    }

    /// Processes a decoded ETT on a reserved ETT PID (`ATSC_ETT_Callback`).
    pub fn on_ett(&mut self, ett_pid: u16, ett: AtscEtt) {
        if (ett.etm_id & 0x02) == 0 || !self.pids.contains_key(&ett_pid) {
            return;
        }

        let (vchannel_id, _) = from_etm_id(ett.etm_id);
        let (program_number, sibling_eit_pid) = {
            let Some(base) = self.pids.get(&ATSC_BASE_PID) else {
                return;
            };
            let (Some(vct), Some(mgt)) = (base.vct.as_ref(), base.mgt.as_ref()) else {
                return;
            };
            let Some(prog) = atsc_translate_vchannel_to_program(vct, vchannel_id) else {
                self.events.push(PsipOutEvent::Warning(format!(
                    "Received EIT for unknown channel {vchannel_id}"
                )));
                return;
            };
            let tt = self.pids.get(&ett_pid).map(|c| c.table_type).unwrap_or(0);
            let sibling = atsc_get_sibling_xtt_pid(mgt, tt);
            (prog, sibling)
        };

        let already_present = self
            .pids
            .get(&ett_pid)
            .and_then(|ctx| ctx.ett_find_by_etm_id(ett.etm_id, ett.version))
            .is_some();
        if already_present {
            return;
        }

        let Some(eit_pid) = sibling_eit_pid else {
            return;
        };

        if let Some(base) = self.pids.get_mut(&ATSC_BASE_PID) {
            if base.a65.is_none() {
                base.a65 = Some(AtscA65Handle::new(None));
            }
        }

        let maybe_epg_event = {
            let base = self.pids.get(&ATSC_BASE_PID);
            let eit_ctx = self.pids.get(&eit_pid);
            match (base, eit_ctx) {
                (Some(b), Some(ec)) => ec
                    .event_find_by_etm_id(ett.etm_id, ett.version)
                    .and_then(|evt| atsc_create_vlc_epg_event(b, evt, Some(&ett))),
                _ => None,
            }
        };

        if let Some(epg_evt) = maybe_epg_event {
            self.events.push(PsipOutEvent::SetGroupEpgEvent {
                program_number,
                event: epg_evt,
            });
        }

        let version = ett.version;
        if let Some(ett_ctx) = self.pids.get_mut(&ett_pid) {
            ett_ctx.insert_ett_ordered(ett);
            ett_ctx.clean_ett_by_channel_version(vchannel_id, version);
        }
    }

    /// Validates a 188-byte TS packet for a registered PSIP PID (`ts_psip_Packet_Push`).
    ///
    /// Returns `Some(payload_slice)` when the packet carries valid PSI payload for an
    /// active PSIP PID context with an attached decoder.
    pub fn packet_push<'a>(&self, pid: u16, pkt: &'a [u8]) -> Option<&'a [u8]> {
        if pkt.len() < 4 || pkt[0] != 0x47 {
            return None;
        }
        let pkt_pid = u16::from_be_bytes([pkt[1] & 0x1F, pkt[2]]);
        if pkt_pid != pid {
            return None;
        }
        let ctx = self.pids.get(&pid)?;
        if !ctx.demux_attached {
            return None;
        }
        let adaptation_control = (pkt[3] >> 4) & 0x03;
        if adaptation_control == 0 || adaptation_control == 2 {
            return None;
        }
        let mut offset = 4usize;
        if adaptation_control == 3 {
            if offset >= pkt.len() {
                return None;
            }
            let adapt_len = pkt[offset] as usize;
            offset += 1 + adapt_len;
        }
        if offset >= pkt.len() {
            return None;
        }
        Some(&pkt[offset..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_a65_ascii(text: &str) -> Vec<u8> {
        let mut buf = Vec::with_capacity(8 + text.len());
        buf.push(1); // number_strings
        buf.extend_from_slice(b"eng"); // ISO 639-2
        buf.push(1); // number_segments
        buf.push(0x00); // compression_type = none
        buf.push(0x00); // mode = Basic Latin UTF-16BE prefix 0x00
        buf.push(text.len() as u8);
        buf.extend_from_slice(text.as_bytes());
        buf
    }

    #[test]
    fn etm_id_and_gps_time_roundtrip() {
        let etm = to_etm_id(0x0003, 0x1234);
        assert_eq!(etm & 0x03, 0x02);
        let (vchan, ev_id) = from_etm_id(etm);
        assert_eq!(vchan, 0x0003);
        assert_eq!(ev_id, 0x1234);

        // 2020-01-01T00:00:00Z = 1577836800; GPS epoch offset 315964800, 18 leap seconds
        let gps_sec: u32 = (1_577_836_800 - GPS_UTC_EPOCH_OFFSET + 18) as u32;
        assert_eq!(atsc_a65_gps_time_to_epoch(gps_sec, 18), 1_577_836_800);
        assert_eq!(atsc_a53_get_service_type(2), Some("ATSC Digital Television"));
        assert_eq!(atsc_a53_get_service_type(0), None);
    }

    #[test]
    fn a65_strings_and_content_advisory_decode() {
        let a65 = AtscA65Handle::new(Some("eng"));
        let encoded = encode_a65_ascii("News Hour");
        assert_eq!(a65.decode_multiple_string(&encoded).as_deref(), Some("News Hour"));

        // UTF-16BE 14-byte short name "WXYZ\0\0\0"
        let short_name: [u8; 14] = [
            0x00, b'W', 0x00, b'X', 0x00, b'Y', 0x00, b'Z', 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        assert_eq!(a65.decode_simple_utf16_string(&short_name).as_deref(), Some("WXYZ"));

        // Content advisory descriptor: 1 rating, region=1, 1 dimension (dim=0, val=2), text="TV-PG"
        let advisory_text = encode_a65_ascii("TV-PG");
        let mut cad = vec![0x41, 0x01, 0x01, 0x00, 0x02, advisory_text.len() as u8];
        cad.extend_from_slice(&advisory_text);
        assert_eq!(
            decode_content_advisory_description(&a65, &cad).as_deref(),
            Some("TV-PG")
        );
    }

    #[test]
    fn ett_ordered_insert_binary_search_and_clean() {
        let mut ctx = TsPsipContext::new();
        let make_ett = |vchan: u16, ev: u16, ver: u8| AtscEtt {
            table_id: ATSC_ETT_TABLE_ID,
            extension: vchan,
            version: ver,
            protocol_version: 0,
            etm_id: to_etm_id(vchan, ev),
            etm_data: encode_a65_ascii("Desc"),
            current_next: true,
        };

        ctx.insert_ett_ordered(make_ett(2, 10, 1));
        ctx.insert_ett_ordered(make_ett(1, 20, 1));
        ctx.insert_ett_ordered(make_ett(1, 10, 2));

        assert_eq!(ctx.etts.len(), 3);
        assert!(ctx.ett_find_by_etm_id(to_etm_id(1, 20), 1).is_some());
        assert!(ctx.ett_find_by_etm_id(to_etm_id(1, 20), 2).is_none());

        // Clean channel 1 keeping only version 2
        ctx.clean_ett_by_channel_version(1, 2);
        assert_eq!(ctx.etts.len(), 2);
        assert!(ctx.ett_find_by_etm_id(to_etm_id(1, 20), 1).is_none());
        assert!(ctx.ett_find_by_etm_id(to_etm_id(1, 10), 2).is_some());
        assert!(ctx.ett_find_by_etm_id(to_etm_id(2, 10), 1).is_some());
    }

    #[test]
    fn psip_demux_stt_mgt_vct_eit_ett_flow() {
        let mut demux = TsPsipDemux::new(0x1234);

        // 1. STT section -> attaches MGT and sets network time
        let stt_sec = PsipSection {
            table_id: ATSC_STT_TABLE_ID,
            extension: 0,
            version: 0,
            current_next: true,
            payload: vec![0x00, 0x4E, 0x20, 0x00, 0x00, 18, 0x00, 0x00],
        };
        demux.on_stt_section(ATSC_BASE_PID, &stt_sec);
        let stt_time = demux.network_time.expect("network time set");
        assert!(demux
            .pids
            .get(&ATSC_BASE_PID)
            .unwrap()
            .has_subdecoder(ATSC_MGT_TABLE_ID, 0));

        // 2. MGT -> attaches TVCT + reserves EIT-0 (0x1D00) and ETT-0 (0x1E00) + EAS
        let mgt = AtscMgt {
            version: 1,
            current_next: true,
            tables: vec![
                AtscMgtTable {
                    table_type: ATSC_TABLE_TYPE_TVCT,
                    table_type_pid: ATSC_BASE_PID,
                    table_type_version: 1,
                    number_bytes: 0,
                    descriptors: Vec::new(),
                },
                AtscMgtTable {
                    table_type: ATSC_TABLE_TYPE_EIT_0,
                    table_type_pid: 0x1D00,
                    table_type_version: 1,
                    number_bytes: 0,
                    descriptors: Vec::new(),
                },
                AtscMgtTable {
                    table_type: ATSC_TABLE_TYPE_ETT_0,
                    table_type_pid: 0x1E00,
                    table_type_version: 1,
                    number_bytes: 0,
                    descriptors: Vec::new(),
                },
            ],
        };
        demux.on_mgt(ATSC_BASE_PID, mgt);
        assert!(demux.pids.contains_key(&0x1D00));
        assert!(demux.pids.contains_key(&0x1E00));

        // 3. VCT -> emits group meta
        let vct = AtscVct {
            table_id: ATSC_TVCT_TABLE_ID,
            transport_stream_id: 0x1234,
            version: 1,
            current_next: true,
            cable_vct: false,
            channels: vec![AtscVctChannel {
                short_name: [
                    0x00, b'K', 0x00, b'A', 0x00, b'B', 0x00, b'C', 0, 0, 0, 0, 0, 0,
                ],
                major_channel_number: 7,
                minor_channel_number: 1,
                modulation_mode: 0,
                carrier_frequency: 0,
                channel_tsid: 0x1234,
                program_number: 3,
                etm_location: 1,
                access_controlled: false,
                hidden: false,
                service_type: 2,
                source_id: 1,
                descriptors: Vec::new(),
            }],
        };
        demux.on_vct(ATSC_BASE_PID, vct);
        demux.on_new_table(0x1D00, ATSC_EIT_TABLE_ID, 1);
        demux.on_new_table(0x1E00, ATSC_ETT_TABLE_ID, 1);

        // 4. EIT -> emits SetGroupEpg and tracks current PMT event
        let gps_start = (stt_time - GPS_UTC_EPOCH_OFFSET + 18 - 60) as u32;
        let eit = AtscEit {
            source_id: 1,
            version: 3,
            current_next: true,
            events: vec![AtscEitEvent {
                event_id: 42,
                start_time: gps_start,
                etm_location: 1,
                length_seconds: 1800,
                title: encode_a65_ascii("Morning Show"),
                descriptors: Vec::new(),
            }],
        };
        demux.on_eit(0x1D00, eit);
        assert_eq!(demux.pmt_eit.get(&3).map(|p| p.event_length), Some(1800));

        // 5. ETT section arriving after EIT -> emits SetGroupEpgEvent with long description
        let etm_id = to_etm_id(1, 42);
        let mut ett_payload = vec![0x00];
        ett_payload.extend_from_slice(&etm_id.to_be_bytes());
        ett_payload.extend_from_slice(&encode_a65_ascii("Live local news and weather."));
        let ett_sec = PsipSection {
            table_id: ATSC_ETT_TABLE_ID,
            extension: 1,
            version: 3,
            current_next: true,
            payload: ett_payload,
        };
        demux.on_ett_section(0x1E00, &ett_sec);

        let events = demux.drain_events();
        assert!(events.iter().any(|e| matches!(
            e,
            PsipOutEvent::SetGroupMeta { program_number: 3, meta }
            if meta.get("Title") == Some("KABC")
                && meta.get("Type") == Some("ATSC Digital Television")
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            PsipOutEvent::SetGroupEpg { program_number: 3, epg }
            if epg.present && epg.events.len() == 1 && epg.events[0].name.as_deref() == Some("Morning Show")
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            PsipOutEvent::SetGroupEpgEvent { program_number: 3, event }
            if event.id == 42 && event.description.as_deref() == Some("Live local news and weather.")
        )));
    }
}
