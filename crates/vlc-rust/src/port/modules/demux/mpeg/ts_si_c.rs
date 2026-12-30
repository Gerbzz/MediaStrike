//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_si.c`
//! (and companion constants from `modules/demux/mpeg/ts_si.h`, `ts_arib.h`,
//! and `modules/demux/dvb-text.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/mpeg/ts_si.c` (~848 LOC)
//! - Copyright (C) 2014-2016 VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

// ---------------------------------------------------------------------------
// SI PIDs, Table IDs, Running Status & Descriptor Tags (ts_si.h / ts_arib.h)
// ---------------------------------------------------------------------------

pub const TS_SI_SDT_PID: u16 = 0x11;
pub const TS_SI_EIT_PID: u16 = 0x12;
pub const TS_SI_TDT_PID: u16 = 0x14;
pub const TS_ARIB_CDT_PID: u16 = 0x29;

pub const TS_SI_SDT_ACTUAL_TABLE_ID: u8 = 0x42;
pub const TS_SI_EIT_PF_ACTUAL_TABLE_ID: u8 = 0x4e;
pub const TS_SI_EIT_SCHEDULE_MIN_TABLE_ID: u8 = 0x50;
pub const TS_SI_EIT_SCHEDULE_MAX_TABLE_ID: u8 = 0x5f;
pub const TS_SI_TDT_TABLE_ID: u8 = 0x70;
pub const TS_SI_TOT_TABLE_ID: u8 = 0x73;
pub const TS_ARIB_CDT_TABLE_ID: u8 = 0xC8;

pub const TS_SI_RUNSTATUS_UNDEFINED: u8 = 0x00;
pub const TS_SI_RUNSTATUS_STOPPED: u8 = 0x01;
pub const TS_SI_RUNSTATUS_STARTING: u8 = 0x02;
pub const TS_SI_RUNSTATUS_PAUSING: u8 = 0x03;
pub const TS_SI_RUNSTATUS_RUNNING: u8 = 0x04;
pub const TS_SI_RUNSTATUS_OFF_AIR: u8 = 0x05;

pub const TS_SI_DR_SERVICE: u8 = 0x48;
pub const TS_SI_DR_SHORT_EVENT: u8 = 0x4d;
pub const TS_SI_DR_EXTENDED_EVENT: u8 = 0x4e;
pub const TS_SI_DR_PARENTAL_RATING: u8 = 0x55;
pub const TS_ARIB_DR_LOGO_TRANSMISSION: u8 = 0xCF;

pub const TS_ARIB_CDT_DATA_TYPE_LOGO: u8 = 0x01;
pub const TS_ARIB_LOGO_TYPE_HD_LARGE: u8 = 0x05;
pub const TS_ARIB_LOGO_TYPE_HD_SMALL: u8 = 0x02;
pub const TS_ARIB_LOGO_TYPE_SD43_LARGE: u8 = 0x03;
pub const TS_ARIB_LOGO_TYPE_SD43_SMALL: u8 = 0x00;
pub const TS_ARIB_LOGO_TYPE_SD169_LARGE: u8 = 0x04;
pub const TS_ARIB_LOGO_TYPE_SD169_SMALL: u8 = 0x01;

/// Fixed JST (+09:00) offset in seconds applied to ARIB-B10 TDT and EIT times.
pub const ARIB_JST_OFFSET_SECS: i64 = 9 * 3600;

/// SKY DE / BetaDigital network ID known to send ISO-8859-1 without charset switch byte.
pub const SKY_DE_NETWORK_ID: u16 = 133;

/// MPEG-TS packet size in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// DVB service types for service descriptor (`0x48`), indices `0x00..=0x10`.
pub const DVB_SERVICE_TYPES: [&str; 17] = [
    "Reserved",
    "Digital television service",
    "Digital radio sound service",
    "Teletext service",
    "NVOD reference service",
    "NVOD time-shifted service",
    "Mosaic service",
    "PAL coded signal",
    "SECAM coded signal",
    "D/D2-MAC",
    "FM Radio",
    "NTSC coded signal",
    "Data broadcast service",
    "Reserved for Common Interface Usage",
    "RCS Map (see EN 301 790 [35])",
    "RCS FLS (see EN 301 790 [35])",
    "DVB MHP service",
];

/// DVB running status descriptions, indices `0x00..=0x04`.
pub const DVB_RUNNING_STATUS_NAMES: [&str; 5] = [
    "Unknown",
    "Not running",
    "Starts in a few seconds",
    "Pausing",
    "Running",
];

/// Broadcasters known to emit ISO-8859-1 without a leading character-table byte.
pub const BROKEN_PROVIDERS: [&str; 4] = [
    "CSAT",   // CanalSat FR
    "GR1",    // France televisions
    "MULTI4", // NT1
    "MR5",    // France 2/M6 HD
];

// ---------------------------------------------------------------------------
// Core TS / SI Enums & Context Types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsStandard {
    #[default]
    Auto,
    Mpeg,
    Dvb,
    Arib,
    Atsc,
    Tdmb,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsCreationMode {
    #[default]
    DelayEs,
    CreateEs,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Unused,
    Pat,
    Pmt,
    Stream,
    Si,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SiTableAction {
    Ignore,
    AttachSdt { table_id: u8, extension: u16 },
    AttachEit { table_id: u8, extension: u16 },
    AttachTdt { table_id: u8, extension: u16 },
    AttachAribCdtRaw { table_id: u8, extension: u16 },
}

/// Mirror of `struct ts_si_context_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSiContext {
    pub decoder_attached: bool,
    pub i_version: i32,
    pub sub_decoders: Vec<(u8, u16)>,
    pub pushed_packets: Vec<[u8; TS_PACKET_SIZE]>,
    pub reset_count: u32,
}

impl Default for TsSiContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TsSiContext {
    pub fn new() -> Self {
        Self {
            decoder_attached: false,
            i_version: -1,
            sub_decoders: Vec::new(),
            pushed_packets: Vec::new(),
            reset_count: 0,
        }
    }

    pub fn has_sub_decoder(&self, table_id: u8, extension: u16) -> bool {
        self.sub_decoders
            .iter()
            .any(|&(tid, ext)| tid == table_id && ext == extension)
    }

    pub fn attach_sub_decoder(&mut self, table_id: u8, extension: u16) -> bool {
        if self.has_sub_decoder(table_id, extension) {
            return false;
        }
        self.sub_decoders.push((table_id, extension));
        true
    }

    pub fn reset_decoder(&mut self) {
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

/// Representation of an SI PID entry (`ts_pid_t` with `TYPE_SI`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSiPid {
    pub i_pid: u16,
    pub pid_type: TsPidType,
    pub ctx: Option<TsSiContext>,
    pub filtered: bool,
}

impl TsSiPid {
    pub fn new_si(i_pid: u16) -> Self {
        Self {
            i_pid,
            pid_type: TsPidType::Si,
            ctx: Some(TsSiContext::new()),
            filtered: false,
        }
    }
}

/// Allocates a new `TsSiContext` (`ts_si_context_New`).
pub fn ts_si_context_new() -> TsSiContext {
    TsSiContext::new()
}

/// Detaches and drops a `TsSiContext` (`ts_si_context_Delete`).
pub fn ts_si_context_delete(mut ctx: TsSiContext) {
    ctx.decoder_attached = false;
    ctx.sub_decoders.clear();
}

/// Attaches the SI demux decoder to an SI PID (`ts_attach_SI_Tables_Decoders`).
pub fn ts_attach_si_tables_decoders(pid: &mut TsSiPid) -> bool {
    if pid.pid_type != TsPidType::Si {
        return false;
    }
    let Some(ctx) = pid.ctx.as_mut() else {
        return false;
    };
    if ctx.decoder_attached {
        return true;
    }
    ctx.decoder_attached = true;
    true
}

/// Pushes a 188-byte TS packet into the SI PID's decoder (`ts_si_Packet_Push`).
pub fn ts_si_packet_push(pid: &mut TsSiPid, pkt_buffer: &[u8]) -> bool {
    if pid.pid_type != TsPidType::Si || pkt_buffer.len() < TS_PACKET_SIZE {
        return false;
    }
    let Some(ctx) = pid.ctx.as_mut() else {
        return false;
    };
    if !ctx.decoder_attached {
        return false;
    }
    let mut pkt = [0u8; TS_PACKET_SIZE];
    pkt.copy_from_slice(&pkt_buffer[..TS_PACKET_SIZE]);
    ctx.pushed_packets.push(pkt);
    true
}

/// Pure-Rust equivalent of `SINewTableCallBack` routing logic.
pub fn si_new_table_action(pid: u16, table_id: u8, extension: u16) -> SiTableAction {
    if pid == TS_SI_SDT_PID && table_id == TS_SI_SDT_ACTUAL_TABLE_ID {
        SiTableAction::AttachSdt {
            table_id,
            extension,
        }
    } else if pid == TS_SI_EIT_PID
        && (table_id == TS_SI_EIT_PF_ACTUAL_TABLE_ID
            || (TS_SI_EIT_SCHEDULE_MIN_TABLE_ID..=TS_SI_EIT_SCHEDULE_MAX_TABLE_ID)
                .contains(&table_id))
    {
        SiTableAction::AttachEit {
            table_id,
            extension,
        }
    } else if pid == TS_SI_TDT_PID
        && (table_id == TS_SI_TDT_TABLE_ID || table_id == TS_SI_TOT_TABLE_ID)
    {
        SiTableAction::AttachTdt {
            table_id,
            extension,
        }
    } else if pid == TS_ARIB_CDT_PID && table_id == TS_ARIB_CDT_TABLE_ID {
        SiTableAction::AttachAribCdtRaw {
            table_id,
            extension,
        }
    } else {
        SiTableAction::Ignore
    }
}

/// Applies `SINewTableCallBack` against a `TsSiPid` context, registering sub-decoders.
pub fn si_new_table_callback(pid: &mut TsSiPid, table_id: u8, extension: u16) -> SiTableAction {
    let action = si_new_table_action(pid.i_pid, table_id, extension);
    if let Some(ctx) = pid.ctx.as_mut() {
        match action {
            SiTableAction::AttachSdt { .. }
            | SiTableAction::AttachEit { .. }
            | SiTableAction::AttachTdt { .. } => {
                ctx.attach_sub_decoder(table_id, extension);
            }
            SiTableAction::AttachAribCdtRaw { .. } => {
                if !ctx.has_sub_decoder(table_id, extension) {
                    ctx.attach_sub_decoder(table_id, extension);
                }
            }
            SiTableAction::Ignore => {}
        }
    }
    action
}

// ---------------------------------------------------------------------------
// DVBPSI-Compatible SI Table & Descriptor Structures
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiDescriptor {
    pub tag: u8,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiSdtService {
    pub service_id: u16,
    pub eit_schedule: bool,
    pub eit_present: bool,
    pub running_status: u8,
    pub free_ca: bool,
    pub descriptors: Vec<DvbPsiDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiSdt {
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub network_id: u16,
    pub services: Vec<DvbPsiSdtService>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DvbPsiTot {
    pub utc_time: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiEitEvent {
    pub event_id: u16,
    pub start_time: u64,
    pub duration: u32,
    pub running_status: u8,
    pub free_ca: bool,
    pub descriptors: Vec<DvbPsiDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiEit {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub ts_id: u16,
    pub network_id: u16,
    pub segment_last_section_number: u8,
    pub last_table_id: u8,
    pub events: Vec<DvbPsiEitEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbPsiPsiSection {
    pub payload: Vec<u8>,
}

// ---------------------------------------------------------------------------
// Decoded Descriptors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceDescriptor {
    pub service_type: u8,
    pub service_provider_name: Vec<u8>,
    pub service_name: Vec<u8>,
}

impl ServiceDescriptor {
    /// Decodes a DVB Service Descriptor (`0x48`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() < 3 {
            return None;
        }
        let service_type = data[0];
        let prov_len = data[1] as usize;
        if 2 + prov_len >= data.len() {
            return None;
        }
        let service_provider_name = data[2..2 + prov_len].to_vec();
        let name_len = data[2 + prov_len] as usize;
        let name_start = 3 + prov_len;
        if name_start + name_len > data.len() {
            return None;
        }
        let service_name = data[name_start..name_start + name_len].to_vec();
        Some(Self {
            service_type,
            service_provider_name,
            service_name,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortEventDescriptor {
    pub iso_639_code: [u8; 3],
    pub event_name: Vec<u8>,
    pub text: Vec<u8>,
}

impl ShortEventDescriptor {
    /// Decodes a DVB Short Event Descriptor (`0x4d`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() < 5 {
            return None;
        }
        let iso_639_code = [data[0], data[1], data[2]];
        let name_len = data[3] as usize;
        if 4 + name_len >= data.len() {
            return None;
        }
        let event_name = data[4..4 + name_len].to_vec();
        let text_len = data[4 + name_len] as usize;
        let text_start = 5 + name_len;
        if text_start + text_len > data.len() {
            return None;
        }
        let text = data[text_start..text_start + text_len].to_vec();
        Some(Self {
            iso_639_code,
            event_name,
            text,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendedEventItem {
    pub item_description: Vec<u8>,
    pub item: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtendedEventDescriptor {
    pub descriptor_number: u8,
    pub last_descriptor_number: u8,
    pub iso_639_code: [u8; 3],
    pub items: Vec<ExtendedEventItem>,
    pub text: Vec<u8>,
}

impl ExtendedEventDescriptor {
    /// Decodes a DVB Extended Event Descriptor (`0x4e`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() < 6 {
            return None;
        }
        let descriptor_number = (data[0] >> 4) & 0x0f;
        let last_descriptor_number = data[0] & 0x0f;
        let iso_639_code = [data[1], data[2], data[3]];
        let length_of_items = data[4] as usize;
        let items_end = 5 + length_of_items;
        if items_end >= data.len() {
            return None;
        }
        let mut items = Vec::new();
        let mut pos = 5;
        while pos < items_end {
            let desc_len = data[pos] as usize;
            pos += 1;
            if pos + desc_len >= items_end {
                return None;
            }
            let item_description = data[pos..pos + desc_len].to_vec();
            pos += desc_len;

            let item_len = data[pos] as usize;
            pos += 1;
            if pos + item_len > items_end {
                return None;
            }
            let item = data[pos..pos + item_len].to_vec();
            pos += item_len;

            items.push(ExtendedEventItem {
                item_description,
                item,
            });
        }
        let text_len = data[items_end] as usize;
        let text_start = items_end + 1;
        if text_start + text_len > data.len() {
            return None;
        }
        let text = data[text_start..text_start + text_len].to_vec();
        Some(Self {
            descriptor_number,
            last_descriptor_number,
            iso_639_code,
            items,
            text,
        })
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ParentalRatingEntry {
    pub country_code: [u8; 3],
    pub rating: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentalRatingDescriptor {
    pub ratings: Vec<ParentalRatingEntry>,
}

impl ParentalRatingDescriptor {
    /// Decodes a DVB Parental Rating Descriptor (`0x55`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() % 4 != 0 {
            return None;
        }
        let mut ratings = Vec::with_capacity(data.len() / 4);
        for chunk in data.chunks_exact(4) {
            ratings.push(ParentalRatingEntry {
                country_code: [chunk[0], chunk[1], chunk[2]],
                rating: chunk[3],
            });
        }
        Some(Self { ratings })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribLogoDescriptor {
    pub transmission_mode: u8,
    pub logo_id: i32,
    pub logo_version: u16,
    pub download_data_id: u16,
    pub logo_char: Vec<u8>,
}

impl AribLogoDescriptor {
    /// Decodes an ARIB-B10 Logo Transmission Descriptor (`0xCF`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.is_empty() {
            return None;
        }
        let transmission_mode = data[0];
        let mut desc = Self {
            transmission_mode,
            logo_id: -1,
            logo_version: 0,
            download_data_id: 0,
            logo_char: Vec::new(),
        };
        match transmission_mode {
            0x01 => {
                if data.len() < 7 {
                    return None;
                }
                desc.logo_id = (((data[1] as i32) & 0x01) << 8) | (data[2] as i32);
                desc.logo_version = (((data[3] as u16) & 0x0f) << 8) | (data[4] as u16);
                desc.download_data_id = ((data[5] as u16) << 8) | (data[6] as u16);
            }
            0x02 => {
                if data.len() < 3 {
                    return None;
                }
                desc.logo_id = (((data[1] as i32) & 0x01) << 8) | (data[2] as i32);
            }
            0x03 => {
                desc.logo_char = data[1..].to_vec();
            }
            _ => {
                // Mode 0x00 in ts_si.c checks `i_transmission_mode == 0` / `1`; support raw 6-byte form.
                if data.len() >= 7 {
                    desc.logo_id = (((data[1] as i32) & 0x01) << 8) | (data[2] as i32);
                    desc.logo_version = (((data[3] as u16) & 0x0f) << 8) | (data[4] as u16);
                    desc.download_data_id = ((data[5] as u16) << 8) | (data[6] as u16);
                }
            }
        }
        Some(desc)
    }
}

// ---------------------------------------------------------------------------
// EPG / PMT / Attachment / Demux State Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgDescriptionItem {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpgEvent {
    pub event_id: u16,
    pub start: i64,
    pub duration: i32,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub description_items: Vec<VlcEpgDescriptionItem>,
    pub rating: i32,
}

impl VlcEpgEvent {
    pub fn new(event_id: u16, start: i64, duration: i32) -> Self {
        Self {
            event_id,
            start,
            duration,
            name: None,
            short_description: None,
            description: None,
            description_items: Vec::new(),
            rating: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEpg {
    pub table_id: u8,
    pub source_id: u16,
    pub events: Vec<VlcEpgEvent>,
    pub current_start: Option<i64>,
    pub present: bool,
}

impl VlcEpg {
    pub fn new(table_id: u8, source_id: u16) -> Self {
        Self {
            table_id,
            source_id,
            events: Vec::new(),
            current_start: None,
            present: false,
        }
    }

    pub fn add_event(&mut self, evt: VlcEpgEvent) -> bool {
        self.events.push(evt);
        true
    }

    pub fn set_current(&mut self, start: i64) {
        if self.events.iter().any(|e| e.start == start) {
            self.current_start = Some(start);
        }
    }

    pub fn current_event(&self) -> Option<&VlcEpgEvent> {
        let start = self.current_start?;
        self.events.iter().find(|e| e.start == start)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AribLogoAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsPmtAribState {
    pub i_logo_id: i32,
    pub i_download_id: i32,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsPmtEitState {
    pub i_event_start: i64,
    pub i_event_length: i32,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsPmtSiState {
    pub service_id: u16,
    pub arib: TsPmtAribState,
    pub eit: TsPmtEitState,
}

impl TsPmtSiState {
    pub fn new(service_id: u16) -> Self {
        Self {
            service_id,
            arib: TsPmtAribState {
                i_logo_id: -1,
                i_download_id: -1,
            },
            eit: TsPmtEitState::default(),
        }
    }
}

pub const INPUT_UPDATE_META: u32 = 0x0020;

#[derive(Debug, Clone, Default)]
pub struct TsSiDemuxState {
    pub standard: TsStandard,
    pub es_creation: EsCreationMode,
    pub vdr_service: u16,
    pub b_broken_charset: bool,
    pub i_network_time: i64,
    pub i_network_time_update: i64,
    pub updates: u32,
    pub si_pids: HashMap<u16, TsSiPid>,
    pub pmts: HashMap<u16, TsPmtSiState>,
    pub group_meta: HashMap<u16, VlcMeta>,
    pub group_epg: Vec<(u16, VlcEpg)>,
    pub epg_time_updates: Vec<i64>,
    pub attachments: HashMap<String, AribLogoAttachment>,
}

impl TsSiDemuxState {
    pub fn new(standard: TsStandard) -> Self {
        Self {
            standard,
            es_creation: EsCreationMode::CreateEs,
            ..Self::default()
        }
    }

    pub fn attach_si_pid(&mut self, i_pid: u16) -> bool {
        let pid = self
            .si_pids
            .entry(i_pid)
            .or_insert_with(|| TsSiPid::new_si(i_pid));
        if ts_attach_si_tables_decoders(pid) {
            pid.filtered = true;
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------------------
// MJD / BCD Date & Time Conversion (EN 300 468 Annex C)
// ---------------------------------------------------------------------------

/// Decodes a Modified Julian Date (MJD) into `(year, month, day)` (`EITDecodeMjd`).
pub fn eit_decode_mjd(i_mjd: i32) -> (i32, i32, i32) {
    let mjd = i_mjd as f64;
    let yp = ((mjd - 15078.2) / 365.25) as i32;
    let mp = ((mjd - 14956.1 - ((yp as f64 * 365.25) as i32) as f64) / 30.6001) as i32;
    let c = if mp == 14 || mp == 15 { 1 } else { 0 };

    let year = 1900 + yp + c;
    let month = mp - 1 - c * 12;
    let day = i_mjd - 14956 - (yp as f64 * 365.25) as i32 - (mp as f64 * 30.6001) as i32;
    (year, month, day)
}

#[inline]
pub const fn cvt_from_bcd(v: u8) -> i32 {
    (((v >> 4) & 0x0f) as i32) * 10 + ((v & 0x0f) as i32)
}

/// Pure-Rust `timegm`: converts a UTC civil calendar timestamp into Unix seconds.
pub fn civil_to_unix_utc(
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    min: i32,
    sec: i32,
) -> i64 {
    let y = if month <= 2 {
        year as i64 - 1
    } else {
        year as i64
    };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (day as i64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + (hour as i64) * 3_600 + (min as i64) * 60 + (sec as i64)
}

/// Converts a 40-bit DVB UTC_time (`MJD (16b) | HH (8b BCD) | MM (8b BCD) | SS (8b BCD)`)
/// into Unix epoch seconds, or `-1` when all 40 bits are `1` (`EITConvertStartTime`).
pub fn eit_convert_start_time(i_date: u64) -> i64 {
    if (i_date & 0xff_ffff_ffff) == 0xff_ffff_ffff {
        return -1;
    }

    let i_mjd = ((i_date >> 24) & 0xffff) as i32;
    let hour = cvt_from_bcd(((i_date >> 16) & 0xff) as u8);
    let min = cvt_from_bcd(((i_date >> 8) & 0xff) as u8);
    let sec = cvt_from_bcd((i_date & 0xff) as u8);

    let (year, month, day) = eit_decode_mjd(i_mjd);
    civil_to_unix_utc(year, month, day, hour, min, sec)
}

/// Converts a 24-bit BCD duration (`HH | MM | SS`) to seconds (`EITConvertDuration`).
pub fn eit_convert_duration(i_duration: u32) -> i32 {
    cvt_from_bcd(((i_duration >> 16) & 0xff) as u8) * 3600
        + cvt_from_bcd(((i_duration >> 8) & 0xff) as u8) * 60
        + cvt_from_bcd((i_duration & 0xff) as u8)
}

// ---------------------------------------------------------------------------
// DVB / EIT Text Decoding (dvb-text.h + EITConvertToUTF8)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum DvbEncoding {
    Iso6937,
    Iso8859(u8),
    Ucs2Be,
    Utf8,
    RawFallback,
}

fn decode_iso_8859_1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn decode_iso_8859_table(table: u8, bytes: &[u8]) -> String {
    match table {
        1 => decode_iso_8859_1(bytes),
        15 => bytes
            .iter()
            .map(|&b| match b {
                0xA4 => '\u{20AC}',
                0xA6 => '\u{0160}',
                0xA8 => '\u{0161}',
                0xB4 => '\u{017D}',
                0xB8 => '\u{017E}',
                0xBC => '\u{0152}',
                0xBD => '\u{0153}',
                0xBE => '\u{0178}',
                _ => b as char,
            })
            .collect(),
        _ => bytes
            .iter()
            .map(|&b| {
                if b < 0x80 {
                    b as char
                } else {
                    char::from_u32(b as u32).unwrap_or('\u{FFFD}')
                }
            })
            .collect(),
    }
}

fn decode_ucs2_be(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let cp = u16::from_be_bytes([pair[0], pair[1]]);
        if let Some(ch) = char::from_u32(cp as u32) {
            out.push(ch);
        } else {
            out.push('\u{FFFD}');
        }
    }
    out
}

fn decode_iso_6937(bytes: &[u8]) -> String {
    // ISO/IEC 6937 coincides with ASCII for 0x00..=0x7F and maps common diacritic
    // prefixes 0xC1..=0xCF when followed by an ASCII base letter.
    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if (0xC1..=0xCF).contains(&b) && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            let combining = match b {
                0xC1 => Some('\u{0300}'),
                0xC2 => Some('\u{0301}'),
                0xC3 => Some('\u{0302}'),
                0xC4 => Some('\u{0303}'),
                0xC5 => Some('\u{0304}'),
                0xC6 => Some('\u{0306}'),
                0xC7 => Some('\u{0307}'),
                0xC8 => Some('\u{0308}'),
                0xCA => Some('\u{030A}'),
                0xCB => Some('\u{0327}'),
                0xCD => Some('\u{030B}'),
                0xCE => Some('\u{0328}'),
                0xCF => Some('\u{030C}'),
                _ => None,
            };
            if let Some(comb) = combining {
                if next.is_ascii_alphabetic() {
                    out.push(next as char);
                    out.push(comb);
                    i += 2;
                    continue;
                }
            }
        }
        match b {
            0xA4 => out.push('$'),
            0xA8 => out.push('\u{00A4}'),
            0xA9 => out.push('\u{2018}'),
            0xAA => out.push('\u{201C}'),
            0xAB => out.push('\u{00AB}'),
            0xAC => out.push('\u{2190}'),
            0xAD => out.push('\u{2191}'),
            0xAE => out.push('\u{2192}'),
            0xAF => out.push('\u{2193}'),
            0xB4 => out.push('\u{00D7}'),
            0xB8 => out.push('\u{00F7}'),
            0xB9 => out.push('\u{2019}'),
            0xBA => out.push('\u{201D}'),
            0xBB => out.push('\u{00BB}'),
            0xD0 => out.push('\u{2015}'),
            _ => out.push(b as char),
        }
        i += 1;
    }
    out
}

/// Strips DVB emphasis control characters (`0x86`/`0x87`, PUA `0xE086`/`0xE087`)
/// and normalizes DVB CR/LF (`0x8A`, PUA `0xE08A`), matching `vlc_from_EIT`.
fn normalize_eit_control_codes(s: String) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\u{008A}' => out.push_str("\r\n"),
            '\u{0086}' | '\u{0087}' => {}
            '\u{E08A}' => out.push_str("\r\r\n"),
            '\u{E086}' | '\u{E087}' => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Pure-Rust port of `vlc_from_EIT` from `modules/demux/dvb-text.h`.
pub fn vlc_from_eit(buf: &[u8]) -> Option<String> {
    if buf.is_empty() {
        return None;
    }

    let c = buf[0];
    let (encoding, offset) = if c >= 0x20 {
        (DvbEncoding::Iso6937, 0usize)
    } else if c < 32 && ((1u32 << c) & 0x0EFE) != 0 {
        (DvbEncoding::Iso8859(4 + c), 1usize)
    } else {
        match c {
            0x10 => {
                if buf.len() < 3 || buf[1] != 0x00 {
                    return None;
                }
                let table = buf[2];
                if table < 32 && ((1u32 << table) & 0xEFFE) != 0 {
                    (DvbEncoding::Iso8859(table), 3usize)
                } else {
                    return None;
                }
            }
            0x11 | 0x14 => (DvbEncoding::Ucs2Be, 1usize),
            0x12 | 0x13 => (DvbEncoding::RawFallback, 1usize),
            0x15 => (DvbEncoding::Utf8, 1usize),
            _ => return None,
        }
    };

    let payload = &buf[offset..];
    let decoded = match encoding {
        DvbEncoding::Iso6937 => decode_iso_6937(payload),
        DvbEncoding::Iso8859(tbl) => decode_iso_8859_table(tbl, payload),
        DvbEncoding::Ucs2Be => decode_ucs2_be(payload),
        DvbEncoding::Utf8 | DvbEncoding::RawFallback => {
            String::from_utf8_lossy(payload).into_owned()
        }
    };

    Some(normalize_eit_control_codes(decoded))
}

/// Pure-Rust port of `EITConvertToUTF8`.
pub fn eit_convert_to_utf8(
    standard: TsStandard,
    input: &[u8],
    b_broken: bool,
) -> Option<String> {
    if standard == TsStandard::Arib {
        // Basic UTF-8 / ASCII safe decode for ARIB payloads in self-contained mode.
        return Some(String::from_utf8_lossy(input).into_owned());
    }

    let use_broken = b_broken && !input.is_empty() && input[0] > 0x20;
    if use_broken {
        return Some(decode_iso_8859_1(input));
    }

    vlc_from_eit(input)
}

// ---------------------------------------------------------------------------
// SI Table Callbacks (SDT, TDT/TOT, EIT, ARIB CDT)
// ---------------------------------------------------------------------------

/// Checks whether a service provider name belongs to `BROKEN_PROVIDERS`.
pub fn is_broken_provider(provider_name: &[u8]) -> bool {
    BROKEN_PROVIDERS
        .iter()
        .any(|p| provider_name == p.as_bytes())
}

/// Pure-Rust port of `SDTCallBack`.
pub fn sdt_callback(
    state: &mut TsSiDemuxState,
    ctx: &mut TsSiContext,
    sdt: &DvbPsiSdt,
) -> bool {
    if state.es_creation != EsCreationMode::CreateEs
        || !sdt.current_next
        || (sdt.version as i32) == ctx.i_version
    {
        return false;
    }

    // First callback attaches EIT, TDT, and (for ARIB) CDT decoders.
    if ctx.i_version == -1 {
        state.attach_si_pid(TS_SI_EIT_PID);
        state.attach_si_pid(TS_SI_TDT_PID);
        if state.standard == TsStandard::Arib {
            state.attach_si_pid(TS_ARIB_CDT_PID);
        }
    }

    state.b_broken_charset = false;

    for srv in &sdt.services {
        if state.vdr_service != 0 && srv.service_id != state.vdr_service {
            continue;
        }

        let mut meta = VlcMeta::new();
        let mut psz_type: Option<&'static str> = None;
        let mut psz_status: Option<&'static str> = None;

        for dr in &srv.descriptors {
            if dr.tag == TS_SI_DR_SERVICE {
                if let Some(d) = ServiceDescriptor::decode(&dr.data) {
                    if sdt.network_id == SKY_DE_NETWORK_ID {
                        state.b_broken_charset = true;
                    }
                    if is_broken_provider(&d.service_provider_name) {
                        state.b_broken_charset = true;
                    }

                    let str1 = eit_convert_to_utf8(
                        state.standard,
                        &d.service_provider_name,
                        state.b_broken_charset,
                    );
                    let str2 = eit_convert_to_utf8(
                        state.standard,
                        &d.service_name,
                        state.b_broken_charset,
                    );

                    let skip_bogus_libav = str2.as_deref() == Some("Service01");
                    if !skip_bogus_libav {
                        if let Some(title) = str2.as_deref() {
                            meta.set("title", title);
                        }
                        if let Some(publisher) = str1.as_deref() {
                            meta.set("publisher", publisher);
                        }
                        if (0x01..=0x10).contains(&d.service_type) {
                            psz_type = Some(DVB_SERVICE_TYPES[d.service_type as usize]);
                        }
                    }
                }
            } else if state.standard == TsStandard::Arib
                && dr.tag == TS_ARIB_DR_LOGO_TRANSMISSION
            {
                if let Some(pmt) = state.pmts.get_mut(&srv.service_id) {
                    if let Some(logodr) = AribLogoDescriptor::decode(&dr.data) {
                        if logodr.transmission_mode == 0 {
                            pmt.arib.i_logo_id = logodr.logo_id;
                            pmt.arib.i_download_id = logodr.download_data_id as i32;
                        } else if logodr.transmission_mode == 1 {
                            pmt.arib.i_logo_id = logodr.logo_id;
                        }

                        if pmt.arib.i_logo_id > -1 {
                            let art_url = format!(
                                "attachment://onid[{:x}]_channel_logo_id[{:x}]q[{}]",
                                sdt.network_id,
                                logodr.logo_id,
                                TS_ARIB_LOGO_TYPE_HD_LARGE
                            );
                            meta.set("artwork_url", art_url.clone());
                            meta.set("ARTURL", art_url);
                        }
                    }
                }
            }
        }

        if (0x01..=0x04).contains(&srv.running_status) {
            psz_status = Some(DVB_RUNNING_STATUS_NAMES[srv.running_status as usize]);
        }

        if let Some(t) = psz_type {
            meta.set("Type", t);
        }
        if let Some(s) = psz_status {
            meta.set("Status", s);
        }

        state.group_meta.insert(srv.service_id, meta);
    }

    ctx.i_version = sdt.version as i32;
    true
}

/// Pure-Rust port of `TDTCallBack`.
pub fn tdt_callback(
    state: &mut TsSiDemuxState,
    tot: &DvbPsiTot,
    now_unix: i64,
) -> i64 {
    let mut t = eit_convert_start_time(tot.utc_time);
    state.i_network_time_update = now_unix;
    if state.standard == TsStandard::Arib {
        t += ARIB_JST_OFFSET_SECS;
    }
    state.i_network_time = t;

    if let Some(tdt_pid) = state.si_pids.get_mut(&TS_SI_TDT_PID) {
        if let Some(ctx) = tdt_pid.ctx.as_mut() {
            ctx.reset_decoder();
        }
    }

    state.epg_time_updates.push(state.i_network_time);
    state.i_network_time
}

/// Pure-Rust port of `EITExtractDrDescItems`.
pub fn eit_extract_dr_desc_items(
    standard: TsStandard,
    b_broken_charset: bool,
    ext: &ExtendedEventDescriptor,
    evt: &mut VlcEpgEvent,
) {
    if ext.items.is_empty() {
        return;
    }

    let mut prev_idx: Option<usize> = if !evt.description_items.is_empty() {
        Some(evt.description_items.len() - 1)
    } else {
        None
    };

    for item in &ext.items {
        let b_appending = item.item_description.is_empty();
        let mut psz_key: Option<String> = None;

        if !b_appending {
            psz_key = eit_convert_to_utf8(standard, &item.item_description, b_broken_charset);
            if psz_key.is_none() {
                prev_idx = None;
                continue;
            }
        } else if prev_idx.is_none() {
            continue;
        }

        let Some(psz_itm) = eit_convert_to_utf8(standard, &item.item, b_broken_charset) else {
            prev_idx = None;
            continue;
        };

        if b_appending {
            if let Some(idx) = prev_idx {
                if let Some(prev_item) = evt.description_items.get_mut(idx) {
                    prev_item.value.push_str(&psz_itm);
                }
            }
        } else if let Some(key) = psz_key {
            evt.description_items.push(VlcEpgDescriptionItem {
                key,
                value: psz_itm,
            });
            prev_idx = Some(evt.description_items.len() - 1);
        }
    }
}

/// Pure-Rust port of `EITCallBack`.
pub fn eit_callback(state: &mut TsSiDemuxState, eit: &DvbPsiEit) -> Option<VlcEpg> {
    if !eit.current_next {
        return None;
    }

    let mut epg = VlcEpg::new(eit.table_id, eit.extension);
    let mut i_runevt: i64 = 0;
    let mut i_fallbackevt: i64 = 0;

    for ev in &eit.events {
        let mut i_start = eit_convert_start_time(ev.start_time);
        let i_duration = eit_convert_duration(ev.duration);

        if state.standard == TsStandard::Arib {
            i_start += ARIB_JST_OFFSET_SECS;
        }

        if i_start <= 0 {
            continue;
        }

        let mut epgevt = VlcEpgEvent::new(ev.event_id, i_start, i_duration);

        for dr in &ev.descriptors {
            match dr.tag {
                TS_SI_DR_SHORT_EVENT => {
                    if let Some(se) = ShortEventDescriptor::decode(&dr.data) {
                        epgevt.name = eit_convert_to_utf8(
                            state.standard,
                            &se.event_name,
                            state.b_broken_charset,
                        );
                        epgevt.short_description = eit_convert_to_utf8(
                            state.standard,
                            &se.text,
                            state.b_broken_charset,
                        );
                    }
                }
                TS_SI_DR_EXTENDED_EVENT => {
                    if let Some(ee) = ExtendedEventDescriptor::decode(&dr.data) {
                        if !ee.text.is_empty() {
                            if let Some(txt) = eit_convert_to_utf8(
                                state.standard,
                                &ee.text,
                                state.b_broken_charset,
                            ) {
                                match epgevt.description.as_mut() {
                                    Some(existing) => existing.push_str(&txt),
                                    None => epgevt.description = Some(txt),
                                }
                            }
                        }
                        eit_extract_dr_desc_items(
                            state.standard,
                            state.b_broken_charset,
                            &ee,
                            &mut epgevt,
                        );
                    }
                }
                TS_SI_DR_PARENTAL_RATING => {
                    if let Some(pr) = ParentalRatingDescriptor::decode(&dr.data) {
                        let mut i_min_age: i32 = 0;
                        for r in &pr.ratings {
                            if r.rating > 0x00 && r.rating <= 0x0f {
                                let age = (r.rating as i32) + 3;
                                if age > i_min_age {
                                    i_min_age = age;
                                }
                            }
                        }
                        epgevt.rating = i_min_age;
                    }
                }
                _ => {}
            }
        }

        epg.add_event(epgevt);

        match ev.running_status {
            TS_SI_RUNSTATUS_RUNNING => {
                if i_runevt == 0 {
                    i_runevt = i_start;
                }
            }
            TS_SI_RUNSTATUS_UNDEFINED => {
                if i_fallbackevt == 0
                    && i_start <= state.i_network_time
                    && state.i_network_time < i_start + (i_duration as i64)
                {
                    i_fallbackevt = i_start;
                }
            }
            _ => {}
        }
    }

    if i_runevt != 0 || i_fallbackevt != 0 {
        let cur = if i_runevt != 0 {
            i_runevt
        } else {
            i_fallbackevt
        };
        epg.set_current(cur);
    }

    if !epg.events.is_empty() {
        if epg.present {
            if let Some(cur) = epg.current_event() {
                if let Some(pmt) = state.pmts.get_mut(&eit.extension) {
                    pmt.eit.i_event_start = cur.start;
                    pmt.eit.i_event_length = cur.duration;
                }
            }
        }
        epg.present = eit.table_id == TS_SI_EIT_PF_ACTUAL_TABLE_ID;
        state.group_epg.push((eit.extension, epg.clone()));
    }

    Some(epg)
}

/// Pure-Rust port of `ARIB_CDT_RawCallback`.
///
/// Processes ARIB Common Data Table sections carrying HD large channel logos,
/// applying `palette_injector` (mirroring `ts_arib_inject_png_palette`) to produce
/// `image/png` attachments in `state.attachments`.
pub fn arib_cdt_raw_callback<F>(
    state: &mut TsSiDemuxState,
    sections: &[DvbPsiPsiSection],
    mut palette_injector: F,
) -> usize
where
    F: FnMut(&[u8]) -> Option<Vec<u8>>,
{
    let mut inserted = 0usize;

    for section in sections {
        let data = &section.payload;
        if data.len() < (6 + 7 + 1) || data[2] != TS_ARIB_CDT_DATA_TYPE_LOGO {
            continue;
        }

        let i_onid = ((data[0] as u16) << 8) | (data[1] as u16);
        let i_dr_len = (((data[3] as usize) & 0x0f) << 4) | (data[4] as usize);
        if data.len() < i_dr_len + (6 + 7 + 1) {
            continue;
        }

        let mut dmb = &data[5 + i_dr_len..];
        while dmb.len() > 7 {
            let i_logo_type = dmb[0];
            let i_logo_id = (((dmb[1] as i32) & 0x01) << 8) | (dmb[2] as i32);
            let i_size = ((dmb[5] as usize) << 8) | (dmb[6] as usize);

            if 7 + i_size > dmb.len() {
                break;
            }

            let matching_logo = state.pmts.values().any(|pmt| {
                pmt.arib.i_logo_id == i_logo_id && i_logo_type == TS_ARIB_LOGO_TYPE_HD_LARGE
            });

            if matching_logo {
                let name = format!(
                    "onid[{:x}]_channel_logo_id[{:x}]q[{}]",
                    i_onid, i_logo_id, i_logo_type
                );
                if !state.attachments.contains_key(&name) {
                    if let Some(png_bytes) = palette_injector(&dmb[7..7 + i_size]) {
                        state.attachments.insert(
                            name.clone(),
                            AribLogoAttachment {
                                name,
                                mime: "image/png".to_string(),
                                data: png_bytes,
                            },
                        );
                        state.updates |= INPUT_UPDATE_META;
                        inserted += 1;
                    }
                }
            }

            dmb = &dmb[7 + i_size..];
        }
    }

    inserted
}

// ---------------------------------------------------------------------------
// Deterministic Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mjd_start_time_and_duration_conversions() {
        // Unknown 40-bit timestamp (all 1s) -> -1
        assert_eq!(eit_convert_start_time(0xff_ffff_ffff), -1);

        // MJD 51544 = 2000-01-01, 12:34:56 UTC -> 946730096
        let mjd_2000_01_01: u64 = 51544;
        let date = (mjd_2000_01_01 << 24) | (0x12 << 16) | (0x34 << 8) | 0x56;
        assert_eq!(eit_decode_mjd(51544), (2000, 1, 1));
        assert_eq!(eit_convert_start_time(date), 946_730_096);

        // Duration 01:30:45 -> 5445 seconds
        assert_eq!(eit_convert_duration(0x01_30_45), 5445);
    }

    #[test]
    fn test_eit_text_charset_and_control_codes() {
        // UTF-8 selector (0x15) + DVB emphasis (U+0086/U+0087) + CR/LF (U+008A)
        let mut raw = vec![0x15];
        raw.extend_from_slice("Hello\u{0086}World\u{0087}\u{008A}Next".as_bytes());
        assert_eq!(
            eit_convert_to_utf8(TsStandard::Dvb, &raw, false).as_deref(),
            Some("HelloWorld\r\nNext")
        );

        // Broken provider ISO-8859-1 fallback when first byte > 0x20
        let latin1 = [b'C', b'a', b'f', 0xE9];
        assert_eq!(
            eit_convert_to_utf8(TsStandard::Dvb, &latin1, true).as_deref(),
            Some("Café")
        );
    }

    #[test]
    fn test_sdt_callback_attaches_si_pids_and_sets_group_meta() {
        let mut state = TsSiDemuxState::new(TsStandard::Dvb);
        let mut sdt_ctx = ts_si_context_new();

        // Service descriptor: type=0x01 (Digital TV), provider="CSAT", name="Canal+"
        let mut svc_dr = vec![0x01, 4];
        svc_dr.extend_from_slice(b"CSAT");
        svc_dr.push(6);
        svc_dr.extend_from_slice(b"Canal+");

        let sdt = DvbPsiSdt {
            extension: 10,
            version: 3,
            current_next: true,
            network_id: 1,
            services: vec![DvbPsiSdtService {
                service_id: 100,
                eit_schedule: true,
                eit_present: true,
                running_status: TS_SI_RUNSTATUS_RUNNING,
                free_ca: false,
                descriptors: vec![DvbPsiDescriptor {
                    tag: TS_SI_DR_SERVICE,
                    data: svc_dr,
                }],
            }],
        };

        assert!(sdt_callback(&mut state, &mut sdt_ctx, &sdt));
        assert_eq!(sdt_ctx.i_version, 3);
        assert!(state.b_broken_charset);
        assert!(state.si_pids.contains_key(&TS_SI_EIT_PID));
        assert!(state.si_pids.contains_key(&TS_SI_TDT_PID));

        let meta = state.group_meta.get(&100).expect("group meta missing");
        assert_eq!(meta.get("title"), Some("Canal+"));
        assert_eq!(meta.get("publisher"), Some("CSAT"));
        assert_eq!(meta.get("Type"), Some("Digital television service"));
        assert_eq!(meta.get("Status"), Some("Running"));

        // Duplicate version is ignored
        assert!(!sdt_callback(&mut state, &mut sdt_ctx, &sdt));
    }

    #[test]
    fn test_eit_callback_parses_events_ratings_and_tdt_arib_offset() {
        let mut state = TsSiDemuxState::new(TsStandard::Arib);
        state.attach_si_pid(TS_SI_TDT_PID);

        // TDT: 2000-01-01 00:00:00 UTC + 9h JST for ARIB
        let tdt_time = tdt_callback(
            &mut state,
            &DvbPsiTot {
                utc_time: (51544u64 << 24),
            },
            1000,
        );
        assert_eq!(tdt_time, 946_684_800 + ARIB_JST_OFFSET_SECS);
        assert_eq!(state.si_pids[&TS_SI_TDT_PID].ctx.as_ref().unwrap().reset_count, 1);

        // Short event + parental rating (0x09 -> min age 12) + extended event with appended item
        let mut short_dr = vec![b'j', b'p', b'n', 4];
        short_dr.extend_from_slice(b"News");
        short_dr.push(7);
        short_dr.extend_from_slice(b"Evening");

        let mut ext_items = Vec::new();
        ext_items.extend_from_slice(&[4, b'H', b'o', b's', b't', 3, b'A', b'l', b'i']);
        ext_items.extend_from_slice(&[0, 2, b'c', b'e']); // empty key appends to previous item
        let mut ext_dr = vec![0x00, b'j', b'p', b'n', ext_items.len() as u8];
        ext_dr.extend_from_slice(&ext_items);
        ext_dr.push(4);
        ext_dr.extend_from_slice(b"Info");

        let rating_dr = vec![b'J', b'P', b'N', 0x09];

        let eit = DvbPsiEit {
            table_id: TS_SI_EIT_PF_ACTUAL_TABLE_ID,
            extension: 42,
            version: 1,
            current_next: true,
            ts_id: 1,
            network_id: 2,
            segment_last_section_number: 0,
            last_table_id: TS_SI_EIT_PF_ACTUAL_TABLE_ID,
            events: vec![DvbPsiEitEvent {
                event_id: 7,
                start_time: (51544u64 << 24),
                duration: 0x00_30_00,
                running_status: TS_SI_RUNSTATUS_RUNNING,
                free_ca: false,
                descriptors: vec![
                    DvbPsiDescriptor {
                        tag: TS_SI_DR_SHORT_EVENT,
                        data: short_dr,
                    },
                    DvbPsiDescriptor {
                        tag: TS_SI_DR_EXTENDED_EVENT,
                        data: ext_dr,
                    },
                    DvbPsiDescriptor {
                        tag: TS_SI_DR_PARENTAL_RATING,
                        data: rating_dr,
                    },
                ],
            }],
        };

        let epg = eit_callback(&mut state, &eit).expect("EIT should produce EPG");
        assert!(epg.present);
        assert_eq!(epg.events.len(), 1);
        let ev = &epg.events[0];
        assert_eq!(ev.name.as_deref(), Some("News"));
        assert_eq!(ev.short_description.as_deref(), Some("Evening"));
        assert_eq!(ev.description.as_deref(), Some("Info"));
        assert_eq!(ev.rating, 12);
        assert_eq!(ev.description_items.len(), 1);
        assert_eq!(ev.description_items[0].key, "Host");
        assert_eq!(ev.description_items[0].value, "Alice");
        assert_eq!(epg.current_start, Some(946_684_800 + ARIB_JST_OFFSET_SECS));
    }

    #[test]
    fn test_si_table_routing_and_arib_cdt_logo_attachment() {
        let mut pid = TsSiPid::new_si(TS_SI_EIT_PID);
        assert!(ts_attach_si_tables_decoders(&mut pid));
        assert_eq!(
            si_new_table_callback(&mut pid, 0x52, 0x0001),
            SiTableAction::AttachEit {
                table_id: 0x52,
                extension: 0x0001
            }
        );

        let mut pkt = [0u8; TS_PACKET_SIZE];
        pkt[0] = 0x47;
        assert!(ts_si_packet_push(&mut pid, &pkt));

        // ARIB CDT raw section carrying HD_LARGE logo_id=0x15
        let mut state = TsSiDemuxState::new(TsStandard::Arib);
        state.pmts.insert(10, {
            let mut p = TsPmtSiState::new(10);
            p.arib.i_logo_id = 0x15;
            p
        });

        // Header: onid=0x7fe0, data_type=0x01, dr_len=0 -> 5 bytes
        // DMB: type=0x05 (HD_LARGE), logo_id=0x0015, ver=0, size=4, payload=[1,2,3,4] + trailing byte (>= 14 total)
        let section = DvbPsiPsiSection {
            payload: vec![
                0x7f, 0xe0, TS_ARIB_CDT_DATA_TYPE_LOGO, 0x00, 0x00,
                TS_ARIB_LOGO_TYPE_HD_LARGE, 0x00, 0x15, 0x00, 0x00, 0x00, 0x04,
                1, 2, 3, 4,
            ],
        };
        let count = arib_cdt_raw_callback(&mut state, &[section], |raw| Some(raw.to_vec()));
        assert_eq!(count, 1);
        assert_ne!(state.updates & INPUT_UPDATE_META, 0);
        let key = "onid[7fe0]_channel_logo_id[15]q[5]";
        let att = state.attachments.get(key).expect("CDT logo missing");
        assert_eq!(att.mime, "image/png");
        assert_eq!(att.data, vec![1, 2, 3, 4]);
    }
}
