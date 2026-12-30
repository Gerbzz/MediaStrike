//! Pure-Rust port of `videolan/vlc` `modules/access/dtv/en50221.c`
//! (EN 50221 DVB Common Interface transport, session, and application layers).
//!
//! Upstream provenance:
//! - Source file: `modules/access/dtv/en50221.c` (and `en50221.h` / `en50221_capmt.h`)
//! - Copyright (C) 2004-2005 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - Based on code from libdvbci Copyright (C) 2000 Klaus Schmidinger
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt::Write as _;

use crate::prelude::*;

/// Maximum number of Common Interface slots per CAM device.
pub const MAX_CI_SLOTS: usize = 16;
/// Maximum number of concurrent EN 50221 sessions.
pub const MAX_SESSIONS: usize = 32;
/// Maximum number of selected programs tracked for CA_PMT.
pub const MAX_PROGRAMS: usize = 24;
/// Alias matching `CAM_PROG_MAX` in upstream `en50221.c`.
pub const CAM_PROG_MAX: usize = MAX_PROGRAMS;
/// Maximum number of CA system IDs advertised by a CAM.
pub const MAX_CASYSTEM_IDS: usize = 64;

/// Length field high-bit indicator for ASN.1-style multi-byte lengths.
pub const SIZE_INDICATOR: u8 = 0x80;

// ---------------------------------------------------------------------------
// Transport layer constants
// ---------------------------------------------------------------------------

pub const MAX_TPDU_SIZE: usize = 4096;
pub const MAX_TPDU_DATA: usize = MAX_TPDU_SIZE - 4;
pub const DATA_INDICATOR: u8 = 0x80;

pub const T_SB: u8 = 0x80;
pub const T_RCV: u8 = 0x81;
pub const T_CREATE_TC: u8 = 0x82;
pub const T_CTC_REPLY: u8 = 0x83;
pub const T_DELETE_TC: u8 = 0x84;
pub const T_DTC_REPLY: u8 = 0x85;
pub const T_REQUEST_TC: u8 = 0x86;
pub const T_NEW_TC: u8 = 0x87;
pub const T_TC_ERROR: u8 = 0x88;
pub const T_DATA_LAST: u8 = 0xA0;
pub const T_DATA_MORE: u8 = 0xA1;

pub const CAM_READ_TIMEOUT_MS: u64 = 3500;
pub const MAX_TC_RETRIES: usize = 20;

// ---------------------------------------------------------------------------
// Session layer constants
// ---------------------------------------------------------------------------

pub const ST_SESSION_NUMBER: u8 = 0x90;
pub const ST_OPEN_SESSION_REQUEST: u8 = 0x91;
pub const ST_OPEN_SESSION_RESPONSE: u8 = 0x92;
pub const ST_CREATE_SESSION: u8 = 0x93;
pub const ST_CREATE_SESSION_RESPONSE: u8 = 0x94;
pub const ST_CLOSE_SESSION_REQUEST: u8 = 0x95;
pub const ST_CLOSE_SESSION_RESPONSE: u8 = 0x96;

pub const SS_OK: u8 = 0x00;
pub const SS_NOT_ALLOCATED: u8 = 0xF0;

pub const RI_RESOURCE_MANAGER: u32 = 0x0001_0041;
pub const RI_APPLICATION_INFORMATION: u32 = 0x0002_0041;
pub const RI_CONDITIONAL_ACCESS_SUPPORT: u32 = 0x0003_0041;
pub const RI_HOST_CONTROL: u32 = 0x0020_0041;
pub const RI_DATE_TIME: u32 = 0x0024_0041;
pub const RI_MMI: u32 = 0x0040_0041;

// ---------------------------------------------------------------------------
// Application layer constants (AOT tags)
// ---------------------------------------------------------------------------

pub const AOT_NONE: u32 = 0x00_0000;
pub const AOT_PROFILE_ENQ: u32 = 0x9F_8010;
pub const AOT_PROFILE: u32 = 0x9F_8011;
pub const AOT_PROFILE_CHANGE: u32 = 0x9F_8012;
pub const AOT_APPLICATION_INFO_ENQ: u32 = 0x9F_8020;
pub const AOT_APPLICATION_INFO: u32 = 0x9F_8021;
pub const AOT_ENTER_MENU: u32 = 0x9F_8022;
pub const AOT_CA_INFO_ENQ: u32 = 0x9F_8030;
pub const AOT_CA_INFO: u32 = 0x9F_8031;
pub const AOT_CA_PMT: u32 = 0x9F_8032;
pub const AOT_CA_PMT_REPLY: u32 = 0x9F_8033;
pub const AOT_TUNE: u32 = 0x9F_8400;
pub const AOT_REPLACE: u32 = 0x9F_8401;
pub const AOT_CLEAR_REPLACE: u32 = 0x9F_8402;
pub const AOT_ASK_RELEASE: u32 = 0x9F_8403;
pub const AOT_DATE_TIME_ENQ: u32 = 0x9F_8440;
pub const AOT_DATE_TIME: u32 = 0x9F_8441;
pub const AOT_CLOSE_MMI: u32 = 0x9F_8800;
pub const AOT_DISPLAY_CONTROL: u32 = 0x9F_8801;
pub const AOT_DISPLAY_REPLY: u32 = 0x9F_8802;
pub const AOT_TEXT_LAST: u32 = 0x9F_8803;
pub const AOT_TEXT_MORE: u32 = 0x9F_8804;
pub const AOT_KEYPAD_CONTROL: u32 = 0x9F_8805;
pub const AOT_KEYPRESS: u32 = 0x9F_8806;
pub const AOT_ENQ: u32 = 0x9F_8807;
pub const AOT_ANSW: u32 = 0x9F_8808;
pub const AOT_MENU_LAST: u32 = 0x9F_8809;
pub const AOT_MENU_MORE: u32 = 0x9F_880A;
pub const AOT_MENU_ANSW: u32 = 0x9F_880B;
pub const AOT_LIST_LAST: u32 = 0x9F_880C;
pub const AOT_LIST_MORE: u32 = 0x9F_880D;
pub const AOT_SUBTITLE_SEGMENT_LAST: u32 = 0x9F_880E;
pub const AOT_SUBTITLE_SEGMENT_MORE: u32 = 0x9F_880F;
pub const AOT_DISPLAY_MESSAGE: u32 = 0x9F_8810;
pub const AOT_SCENE_END_MARK: u32 = 0x9F_8811;
pub const AOT_SCENE_DONE: u32 = 0x9F_8812;
pub const AOT_SCENE_CONTROL: u32 = 0x9F_8813;
pub const AOT_SUBTITLE_DOWNLOAD_LAST: u32 = 0x9F_8814;
pub const AOT_SUBTITLE_DOWNLOAD_MORE: u32 = 0x9F_8815;
pub const AOT_FLUSH_DOWNLOAD: u32 = 0x9F_8816;
pub const AOT_DOWNLOAD_REPLY: u32 = 0x9F_8817;
pub const AOT_COMMS_CMD: u32 = 0x9F_8C00;
pub const AOT_CONNECTION_DESCRIPTOR: u32 = 0x9F_8C01;
pub const AOT_COMMS_REPLY: u32 = 0x9F_8C02;
pub const AOT_COMMS_SEND_LAST: u32 = 0x9F_8C03;
pub const AOT_COMMS_SEND_MORE: u32 = 0x9F_8C04;
pub const AOT_COMMS_RCV_LAST: u32 = 0x9F_8C05;
pub const AOT_COMMS_RCV_MORE: u32 = 0x9F_8C06;

// ---------------------------------------------------------------------------
// MMI constants
// ---------------------------------------------------------------------------

pub const EN50221_MMI_NONE: i32 = 0;
pub const EN50221_MMI_ENQ: i32 = 1;
pub const EN50221_MMI_ANSW: i32 = 2;
pub const EN50221_MMI_MENU: i32 = 3;
pub const EN50221_MMI_MENU_ANSW: i32 = 4;
pub const EN50221_MMI_LIST: i32 = 5;

pub const DCC_SET_MMI_MODE: u8 = 0x01;
pub const DCC_DISPLAY_CHARACTER_TABLE_LIST: u8 = 0x02;
pub const DCC_INPUT_CHARACTER_TABLE_LIST: u8 = 0x03;
pub const DCC_OVERLAY_GRAPHICS_CHARACTERISTICS: u8 = 0x04;
pub const DCC_FULL_SCREEN_GRAPHICS_CHARACTERISTICS: u8 = 0x05;

pub const MM_HIGH_LEVEL: u8 = 0x01;
pub const MM_LOW_LEVEL_OVERLAY_GRAPHICS: u8 = 0x02;
pub const MM_LOW_LEVEL_FULL_SCREEN_GRAPHICS: u8 = 0x03;

pub const DRI_MMI_MODE_ACK: u8 = 0x01;
pub const DRI_LIST_DISPLAY_CHARACTER_TABLES: u8 = 0x02;
pub const DRI_LIST_INPUT_CHARACTER_TABLES: u8 = 0x03;
pub const DRI_LIST_GRAPHIC_OVERLAY_CHARACTERISTICS: u8 = 0x04;
pub const DRI_LIST_FULL_SCREEN_GRAPHIC_CHARACTERISTICS: u8 = 0x05;
pub const DRI_UNKNOWN_DISPLAY_CONTROL_CMD: u8 = 0xF0;
pub const DRI_UNKNOWN_MMI_MODE: u8 = 0xF1;
pub const DRI_UNKNOWN_CHARACTER_TABLE: u8 = 0xF2;

pub const EF_BLIND: u8 = 0x01;
pub const AI_CANCEL: u8 = 0x00;
pub const AI_ANSWER: u8 = 0x01;

// ---------------------------------------------------------------------------
// DVB CA kernel interface constants (`<linux/dvb/ca.h>`)
// ---------------------------------------------------------------------------

pub const CA_CI: u32 = 1;
pub const CA_CI_LINK: u32 = 2;
pub const CA_CI_PHYS: u32 = 4;
pub const CA_DESCR: u32 = 8;
pub const CA_SC: u32 = 128;

pub const CA_CI_MODULE_PRESENT: u32 = 1;
pub const CA_CI_MODULE_READY: u32 = 2;

pub const CA_ECD: u32 = 1;
pub const CA_NDS: u32 = 2;
pub const CA_DSS: u32 = 4;

// CA_PMT list management & command values
pub const CAPMT_LIST_MGMT_MORE: u8 = 0x00;
pub const CAPMT_LIST_MGMT_FIRST: u8 = 0x01;
pub const CAPMT_LIST_MGMT_LAST: u8 = 0x02;
pub const CAPMT_LIST_MGMT_ONLY: u8 = 0x03;
pub const CAPMT_LIST_MGMT_ADD: u8 = 0x04;
pub const CAPMT_LIST_MGMT_UPDATE: u8 = 0x05;

pub const CAPMT_CMD_OK_DESCRAMBLING: u8 = 0x01;
pub const CAPMT_CMD_OK_MMI: u8 = 0x02;
pub const CAPMT_CMD_QUERY: u8 = 0x03;
pub const CAPMT_CMD_NOT_SELECTED: u8 = 0x04;

// ---------------------------------------------------------------------------
// Hardware / Driver Abstraction Types
// ---------------------------------------------------------------------------

/// CA capabilities mirrored from `ca_caps_t` (`CA_GET_CAP`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaCaps {
    pub slot_num: u32,
    pub slot_type: u32,
    pub descr_num: u32,
    pub descr_type: u32,
}

/// CA slot status mirrored from `ca_slot_info_t` (`CA_GET_SLOT_INFO`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaSlotInfo {
    pub num: u32,
    pub slot_type: u32,
    pub flags: u32,
}

/// Abstraction over the DVB CA device (`fd` ioctl / read / writev / poll).
pub trait CiDevice {
    /// Query CA hardware capabilities (`CA_GET_CAP`).
    fn get_caps(&mut self) -> VlcResult<CaCaps>;
    /// Query status for a specific slot (`CA_GET_SLOT_INFO`).
    fn get_slot_info(&mut self, slot: u32) -> VlcResult<CaSlotInfo>;
    /// Reset a CI slot (`CA_RESET`).
    fn reset_slot(&mut self, slot: u32) -> VlcResult<()>;
    /// Send a high-level CI APDU message (`CA_SEND_MSG`, max 256 bytes).
    fn send_msg(&mut self, msg: &[u8]) -> VlcResult<()>;
    /// Receive a high-level CI APDU message (`CA_GET_MSG`).
    fn get_msg(&mut self) -> VlcResult<Vec<u8>>;
    /// Write a link-layer TPDU (`writev` of header + payload).
    fn write_tpdu(&mut self, header: &[u8], payload: &[u8]) -> VlcResult<()>;
    /// Poll and read a link-layer TPDU (`poll` + `read`, up to `MAX_TPDU_SIZE`).
    fn read_tpdu(&mut self, timeout_ms: u64) -> VlcResult<Vec<u8>>;
    /// Current monotonic VLC tick (`vlc_tick_now()`).
    fn now_ticks(&self) -> VlcTick;
    /// Current UTC Unix timestamp in seconds and local timezone offset in seconds.
    fn current_time_utc(&self) -> (i64, i32) {
        (0, 0)
    }
}

// ---------------------------------------------------------------------------
// CAPMT Info Types (`en50221_capmt.h`)
// ---------------------------------------------------------------------------

/// Elementary stream CA descriptor bundle (`en50221_capmt_es_info_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapmtEsInfo {
    pub stream_type: u8,
    pub es_pid: u16,
    pub descriptors: Vec<u8>,
}

/// Program-level CA PMT description (`en50221_capmt_info_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapmtInfo {
    pub version: u8,
    pub program_number: u16,
    pub program_descriptors: Vec<u8>,
    pub es: Vec<CapmtEsInfo>,
}

impl CapmtInfo {
    /// Create a new `CapmtInfo` (`en50221_capmt_New`).
    pub fn new(version: u8, program_number: u16) -> Self {
        Self {
            version,
            program_number,
            program_descriptors: Vec::new(),
            es: Vec::new(),
        }
    }

    /// Append a raw CA descriptor body (tag `0x09` + length + payload) to program descriptors.
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        if data.len() > u8::MAX as usize {
            return Err(VlcError::InvalidArg("CA descriptor exceeds 255 bytes".into()));
        }
        self.program_descriptors.push(0x09);
        self.program_descriptors.push(data.len() as u8);
        self.program_descriptors.extend_from_slice(data);
        Ok(())
    }

    /// Add an elementary stream entry (`en50221_capmt_EsAdd`).
    pub fn add_es(&mut self, stream_type: u8, es_pid: u16) -> &mut CapmtEsInfo {
        self.es.push(CapmtEsInfo {
            stream_type,
            es_pid,
            descriptors: Vec::new(),
        });
        let idx = self.es.len() - 1;
        &mut self.es[idx]
    }

    /// Return `true` if either program or ES descriptors are present (`CAPMTNeedsDescrambling`).
    pub fn needs_descrambling(&self) -> bool {
        if !self.program_descriptors.is_empty() {
            return true;
        }
        self.es.iter().any(|es| !es.descriptors.is_empty())
    }
}

impl CapmtEsInfo {
    /// Append a raw CA descriptor body (tag `0x09` + length + payload) to ES descriptors.
    pub fn add_ca_descriptor(&mut self, data: &[u8]) -> VlcResult<()> {
        if data.len() > u8::MAX as usize {
            return Err(VlcError::InvalidArg("ES CA descriptor exceeds 255 bytes".into()));
        }
        self.descriptors.push(0x09);
        self.descriptors.push(data.len() as u8);
        self.descriptors.extend_from_slice(data);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Application / Session State Types
// ---------------------------------------------------------------------------

/// MMI object representation (`mmi_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MmiObject {
    #[default]
    None,
    Enq {
        blind: bool,
        text: String,
    },
    Answ {
        ok: bool,
        answ: String,
    },
    Menu {
        title: String,
        subtitle: String,
        bottom: String,
        choices: Vec<String>,
    },
    List {
        title: String,
        subtitle: String,
        bottom: String,
        choices: Vec<String>,
    },
    MenuAnsw {
        choice: u8,
    },
}

impl MmiObject {
    /// Return the upstream `EN50221_MMI_*` integer object type code.
    pub fn object_type(&self) -> i32 {
        match self {
            Self::None => EN50221_MMI_NONE,
            Self::Enq { .. } => EN50221_MMI_ENQ,
            Self::Answ { .. } => EN50221_MMI_ANSW,
            Self::Menu { .. } => EN50221_MMI_MENU,
            Self::MenuAnsw { .. } => EN50221_MMI_MENU_ANSW,
            Self::List { .. } => EN50221_MMI_LIST,
        }
    }
}

/// Supported CA system IDs (`system_ids_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemIds {
    pub ids: Vec<u16>,
}

impl SystemIds {
    /// Check whether `ca_system_id` is supported (`CheckSystemID`).
    /// An empty/dummy high-level CI session (`allow_all = true`) accepts all IDs.
    pub fn check(&self, ca_system_id: u16, allow_all: bool) -> bool {
        if allow_all {
            return true;
        }
        self.ids.contains(&ca_system_id)
    }
}

/// DateTime session state (`date_time_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DateTimeState {
    pub interval_sec: u8,
    pub last_sent: VlcTick,
}

/// Application information received via `AOT_APPLICATION_INFO`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApplicationInfo {
    pub app_type: u8,
    pub manufacturer: u16,
    pub code: u16,
    pub name: String,
}

/// Per-session application-layer state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SessionData {
    #[default]
    None,
    ResourceManager,
    ApplicationInformation(Option<ApplicationInfo>),
    ConditionalAccess {
        system_ids: SystemIds,
        /// High-level `CA_CI` uses a dummy session with no explicit `AOT_CA_INFO`.
        allow_all_ids: bool,
    },
    DateTime(DateTimeState),
    Mmi(MmiObject),
}

/// Session table entry (`en50221_session_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct En50221Session {
    pub slot: u8,
    pub resource_id: u32,
    pub data: SessionData,
}

// ---------------------------------------------------------------------------
// Utility Functions (Length encoding/decoding, DVB text, BCD / MJD)
// ---------------------------------------------------------------------------

/// Decode an EN 50221 length field (`GetLength`), returning `(length, bytes_consumed)`.
pub fn get_length(data: &[u8]) -> VlcResult<(usize, usize)> {
    let first = *data
        .first()
        .ok_or_else(|| VlcError::InvalidArg("empty length field".into()))?;

    if (first & SIZE_INDICATOR) == 0 {
        return Ok((first as usize, 1));
    }

    let count = (first & !SIZE_INDICATOR) as usize;
    if count == 0 || count > 4 {
        return Err(VlcError::InvalidArg(format!(
            "invalid multi-byte length count: {count}"
        )));
    }
    if data.len() < 1 + count {
        return Err(VlcError::InvalidArg(
            "truncated multi-byte length field".into(),
        ));
    }

    let mut len: usize = 0;
    for &b in &data[1..=count] {
        len = (len << 8) | (b as usize);
    }
    Ok((len, 1 + count))
}

/// Encode an EN 50221 length field (`SetLength`), appending bytes into `out`.
pub fn set_length(out: &mut Vec<u8>, length: usize) {
    if length < 128 {
        out.push(length as u8);
    } else if length < 256 {
        out.push(SIZE_INDICATOR | 0x01);
        out.push(length as u8);
    } else if length < 65_536 {
        out.push(SIZE_INDICATOR | 0x02);
        out.push((length >> 8) as u8);
        out.push((length & 0xff) as u8);
    } else if length < 16_777_216 {
        out.push(SIZE_INDICATOR | 0x03);
        out.push((length >> 16) as u8);
        out.push(((length >> 8) & 0xff) as u8);
        out.push((length & 0xff) as u8);
    } else {
        out.push(SIZE_INDICATOR | 0x04);
        out.push(((length >> 24) & 0xff) as u8);
        out.push(((length >> 16) & 0xff) as u8);
        out.push(((length >> 8) & 0xff) as u8);
        out.push((length & 0xff) as u8);
    }
}

/// Decode a 4-byte big-endian resource identifier (`ResourceIdToInt`).
pub fn resource_id_to_u32(data: &[u8]) -> VlcResult<u32> {
    if data.len() < 4 {
        return Err(VlcError::InvalidArg("resource ID shorter than 4 bytes".into()));
    }
    Ok(u32::from_be_bytes([data[0], data[1], data[2], data[3]]))
}

/// Decode a 3-byte APDU object tag (`APDUGetTag`). Returns `AOT_NONE` if `< 3` bytes.
pub fn apdu_get_tag(apdu: &[u8]) -> u32 {
    if apdu.len() >= 3 {
        ((apdu[0] as u32) << 16) | ((apdu[1] as u32) << 8) | (apdu[2] as u32)
    } else {
        AOT_NONE
    }
}

/// Decode an APDU payload length starting after the 3-byte tag (`APDUGetLength`).
/// Returns `(payload_slice, total_apdu_bytes_consumed)` or error if malformed.
pub fn apdu_get_length(apdu: &[u8]) -> VlcResult<(&[u8], usize)> {
    if apdu.len() < 4 {
        return Err(VlcError::InvalidArg("APDU too short for tag+length".into()));
    }
    let (len, hdr_len) = get_length(&apdu[3..])?;
    let start = 3 + hdr_len;
    let end = start.saturating_add(len);
    if end > apdu.len() {
        return Err(VlcError::InvalidArg("APDU payload truncated".into()));
    }
    Ok((&apdu[start..end], end))
}

/// Convert two-digit decimal `0..=99` to packed BCD (`DEC2BCD`).
pub const fn dec2bcd(d: u8) -> u8 {
    ((d / 10) << 4) | (d % 10)
}

/// Encode UTC Unix seconds and local offset seconds into the 7-byte EN 50221 `AOT_DATE_TIME` payload.
pub fn encode_date_time_payload(unix_secs: i64, gmtoff_secs: i32) -> [u8; 7] {
    let days = unix_secs.div_euclid(86_400);
    let sod = unix_secs.rem_euclid(86_400);
    let hour = (sod / 3600) as u8;
    let min = ((sod % 3600) / 60) as u8;
    let sec = (sod % 60) as u8;

    // Civil calendar from Unix days (Howard Hinnant algorithm).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as i32;
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;

    // Match `struct tm.tm_year` (years since 1900) and EN 300 468 / EN 50221 MJD formula.
    let y_tm = year - 1900;
    let l = if m == 1 || m == 2 { 1 } else { 0 };
    let mjd = 14_956
        + d
        + (((y_tm - l) as f64) * 365.25).floor() as i32
        + (((m + 1 + l * 12) as f64) * 30.6001).floor() as i32;

    let offset_min = (gmtoff_secs / 60) as i16;
    let mjd_bytes = (mjd as u16).to_be_bytes();
    let off_bytes = offset_min.to_be_bytes();

    [
        mjd_bytes[0],
        mjd_bytes[1],
        dec2bcd(hour),
        dec2bcd(min),
        dec2bcd(sec),
        off_bytes[0],
        off_bytes[1],
    ]
}

/// Decode DVB EIT / EN 300 468 Annex A text bytes into a UTF-8 `String` (`vlc_from_EIT` equivalent).
pub fn decode_dvb_text(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }

    let (is_utf8, payload) = match raw[0] {
        0x15 => (true, &raw[1..]),
        0x10 if raw.len() >= 3 => (false, &raw[3..]),
        0x01..=0x0B | 0x11..=0x14 => (false, &raw[1..]),
        _ => (false, raw),
    };

    if is_utf8 {
        let mut s = String::from_utf8_lossy(payload).into_owned();
        s.retain(|ch| ch != '\u{0086}' && ch != '\u{0087}');
        return s.replace('\u{008A}', "\n");
    }

    let mut out = String::with_capacity(payload.len());
    for &b in payload {
        match b {
            0x86 | 0x87 => {}
            0x8A => out.push('\n'),
            0x00 => break,
            0x20..=0x7E | 0xA0..=0xFF => out.push(b as char),
            _ if b < 0x20 => {}
            _ => out.push(b as char),
        }
    }
    out
}

/// Extract a GET/POST query parameter value (`HTTPExtractValue`).
pub fn http_extract_value<'a>(uri: &'a str, name: &str) -> Option<(String, &'a str)> {
    let bytes = uri.as_bytes();
    let name_bytes = name.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if let Some(rel) = uri[i..].find(name) {
            let pos = i + rel;
            let valid_prefix =
                pos == 0 || bytes[pos - 1] == b'&' || bytes[pos - 1] == b'\n';
            let after = pos + name_bytes.len();
            let valid_suffix = after < bytes.len() && bytes[after] == b'=';

            if valid_prefix && valid_suffix {
                let val_start = after + 1;
                let rest = &uri[val_start..];
                let val_len = if let Some(amp) = rest.find('&') {
                    amp
                } else if let Some(nl) = rest.find('\n') {
                    if nl > 0 && rest.as_bytes()[nl - 1] == b'\r' {
                        nl - 1
                    } else {
                        nl
                    }
                } else {
                    rest.len()
                };
                let val = rest[..val_len].to_string();
                let next = &rest[val_len..];
                return Some((val, next));
            }
            i = pos + 1;
        } else {
            break;
        }
    }

    None
}

// ---------------------------------------------------------------------------
// CA Descriptor & CAPMT Serialization Helpers
// ---------------------------------------------------------------------------

/// Filter and optionally copy matching tag-`0x09` CA descriptors (`CopyDescriptors`).
pub fn copy_descriptors(
    drdata: &[u8],
    system_ids: Option<&SystemIds>,
    allow_all_ids: bool,
    dest: Option<&mut Vec<u8>>,
) -> VlcResult<usize> {
    let mut total = 0usize;
    let mut offset = 0usize;
    let mut dest = dest;

    while offset < drdata.len() {
        if drdata.len() - offset < 2 {
            return Err(VlcError::InvalidArg("truncated CA descriptor header".into()));
        }
        if drdata[offset] != 0x09 {
            return Err(VlcError::InvalidArg(format!(
                "expected CA descriptor tag 0x09, found 0x{:02x}",
                drdata[offset]
            )));
        }
        let dr_len = drdata[offset + 1] as usize;
        let full_len = dr_len + 2;
        if drdata.len() - offset < full_len || dr_len < 2 {
            return Err(VlcError::InvalidArg("truncated CA descriptor payload".into()));
        }

        let sys_id = u16::from_be_bytes([drdata[offset + 2], drdata[offset + 3]]);
        let supported = match system_ids {
            Some(ids) => ids.check(sys_id, allow_all_ids),
            None => true,
        };

        if supported {
            if let Some(ref mut out) = dest {
                out.extend_from_slice(&drdata[offset..offset + full_len]);
            }
            total += full_len;
        }
        offset += full_len;
    }

    Ok(total)
}

fn capmt_append_header(
    out: &mut Vec<u8>,
    info: &CapmtInfo,
    system_ids: Option<&SystemIds>,
    allow_all_ids: bool,
    list_mgt: u8,
    prog_cad_size: usize,
    cmd: u8,
) -> VlcResult<()> {
    out.push(list_mgt);
    out.push((info.program_number >> 8) as u8);
    out.push((info.program_number & 0xff) as u8);
    out.push(((info.version & 0x1f) << 1) | 0x01);

    if prog_cad_size > 0 {
        let len_field = prog_cad_size + 1;
        out.push((len_field >> 8) as u8);
        out.push((len_field & 0xff) as u8);
        out.push(cmd);
        copy_descriptors(&info.program_descriptors, system_ids, allow_all_ids, Some(out))?;
    } else {
        out.push(0);
        out.push(0);
    }

    Ok(())
}

fn capmt_append_es(
    out: &mut Vec<u8>,
    es: &CapmtEsInfo,
    system_ids: Option<&SystemIds>,
    allow_all_ids: bool,
    es_cad_size: usize,
    cmd: u8,
) -> VlcResult<()> {
    out.push(es.stream_type);
    out.push((es.es_pid >> 8) as u8);
    out.push((es.es_pid & 0xff) as u8);

    if es_cad_size > 0 {
        let len_field = es_cad_size + 1;
        out.push((len_field >> 8) as u8);
        out.push((len_field & 0xff) as u8);
        out.push(cmd);
        copy_descriptors(&es.descriptors, system_ids, allow_all_ids, Some(out))?;
    } else {
        out.push(0);
        out.push(0);
    }

    Ok(())
}

/// Build an EN 50221 `AOT_CA_PMT` payload (`CAPMTBuild`).
/// Returns `Ok(None)` when no compatible CA system IDs match.
pub fn build_capmt(
    info: &CapmtInfo,
    system_ids: Option<&SystemIds>,
    allow_all_ids: bool,
    list_mgt: u8,
    cmd: u8,
) -> VlcResult<Option<Vec<u8>>> {
    let cad_program_size = copy_descriptors(
        &info.program_descriptors,
        system_ids,
        allow_all_ids,
        None,
    )?;
    let mut cad_total_size = cad_program_size;

    for es in &info.es {
        cad_total_size += copy_descriptors(&es.descriptors, system_ids, allow_all_ids, None)?;
    }

    if cad_total_size == 0 {
        return Ok(None);
    }

    let mut capmt = Vec::with_capacity(7 + cad_total_size + info.es.len() * 6);
    capmt_append_header(
        &mut capmt,
        info,
        system_ids,
        allow_all_ids,
        list_mgt,
        cad_program_size,
        cmd,
    )?;

    for es in &info.es {
        let es_cad_size = copy_descriptors(&es.descriptors, system_ids, allow_all_ids, None)?;
        if es_cad_size > 0 || cad_program_size > 0 {
            capmt_append_es(&mut capmt, es, system_ids, allow_all_ids, es_cad_size, cmd)?;
        }
    }

    Ok(Some(capmt))
}

// ---------------------------------------------------------------------------
// Core CAM State Machine (`cam_t`)
// ---------------------------------------------------------------------------

/// Pure-Rust EN 50221 Conditional Access Module state machine (`cam_t`).
pub struct Cam<D: CiDevice> {
    pub device: D,
    pub ca_type: u32,
    pub timeout: VlcTick,
    pub next_event: VlcTick,
    pub nb_slots: usize,
    pub active_slot: [bool; MAX_CI_SLOTS],
    pub tc_has_data: [bool; MAX_CI_SLOTS],
    pub slot_mmi_expected: [bool; MAX_CI_SLOTS],
    pub slot_mmi_undisplayed: [bool; MAX_CI_SLOTS],
    pub sessions: [En50221Session; MAX_SESSIONS],
    pub selected_programs: [Option<CapmtInfo>; MAX_PROGRAMS],
    pub selected_program_count: usize,
    pub logs: Vec<String>,
}

impl<D: CiDevice> Cam<D> {
    fn log(&mut self, level: &str, msg: impl Into<String>) {
        self.logs.push(format!("[{level}] {}", msg.into()));
    }

    /// Initialize the CAM for EN 50221 (`en50221_Init`).
    pub fn init(mut device: D) -> VlcResult<Self> {
        let caps = device.get_caps()?;
        let mut logs = Vec::new();
        logs.push(format!(
            "[dbg] CA interface with {} slot(s)",
            caps.slot_num
        ));
        if (caps.slot_type & CA_CI) != 0 {
            logs.push("[dbg]  CI high level interface type".to_string());
        }
        if (caps.slot_type & CA_CI_LINK) != 0 {
            logs.push("[dbg]  CI link layer level interface type".to_string());
        }
        if (caps.slot_type & CA_CI_PHYS) != 0 {
            logs.push(
                "[dbg]  CI physical layer level interface type (not supported)".to_string(),
            );
        }
        if (caps.slot_type & CA_DESCR) != 0 {
            logs.push("[dbg]  built-in descrambler detected".to_string());
        }
        if (caps.slot_type & CA_SC) != 0 {
            logs.push("[dbg]  simple smart card interface".to_string());
        }
        logs.push(format!(
            "[dbg] {} available descrambler(s) (keys)",
            caps.descr_num
        ));
        if (caps.descr_type & CA_ECD) != 0 {
            logs.push("[dbg]  ECD scrambling system supported".to_string());
        }
        if (caps.descr_type & CA_NDS) != 0 {
            logs.push("[dbg]  NDS scrambling system supported".to_string());
        }
        if (caps.descr_type & CA_DSS) != 0 {
            logs.push("[dbg]  DSS scrambling system supported".to_string());
        }

        if caps.slot_num == 0 {
            return Err(VlcError::Unsupported("CAM module without slots".into()));
        }

        let nb_slots = (caps.slot_num as usize).min(MAX_CI_SLOTS);
        let sessions = std::array::from_fn(|_| En50221Session::default());
        let selected_programs = std::array::from_fn(|_| None);

        let mut cam = Self {
            device,
            ca_type: 0,
            timeout: vlc_tick_from_ms(100),
            next_event: 0,
            nb_slots,
            active_slot: [false; MAX_CI_SLOTS],
            tc_has_data: [false; MAX_CI_SLOTS],
            slot_mmi_expected: [false; MAX_CI_SLOTS],
            slot_mmi_undisplayed: [false; MAX_CI_SLOTS],
            sessions,
            selected_programs,
            selected_program_count: 0,
            logs,
        };

        if (caps.slot_type & CA_CI_LINK) != 0 {
            cam.ca_type = CA_CI_LINK;
            for slot in 0..cam.nb_slots {
                if let Err(err) = cam.device.reset_slot(slot as u32) {
                    cam.log(
                        "err",
                        format!("en50221_Init: couldn't reset slot {slot}: {err}"),
                    );
                }
            }
            cam.timeout = vlc_tick_from_ms(100);
            cam.next_event = 0;
        } else if (caps.slot_type & CA_CI) != 0 {
            cam.ca_type = CA_CI;
            let info = cam.device.get_slot_info(0)?;
            if info.flags == 0 {
                return Err(VlcError::NotFound("no CAM inserted".into()));
            }

            // Allocate a dummy high-level CA session at session_id = 1.
            cam.sessions[0].resource_id = RI_CONDITIONAL_ACCESS_SUPPORT;
            cam.sessions[0].data = SessionData::ConditionalAccess {
                system_ids: SystemIds::default(),
                allow_all_ids: true,
            };

            cam.apdu_send(1, AOT_APPLICATION_INFO_ENQ, &[])?;
            let msg = cam.device.get_msg()?;
            if msg.len() >= 10 && msg[8] == 0xff && msg[9] == 0xff {
                return Err(VlcError::Generic(
                    "CAM returns garbage as application info".into(),
                ));
            }
            if msg.len() >= 12 {
                let id = ((msg[8] as u16) << 8) | (msg[9] as u16);
                let name = String::from_utf8_lossy(&msg[12..])
                    .trim_end_matches('\0')
                    .to_string();
                cam.log("dbg", format!("found CAM {name} using id 0x{id:x}"));
            }
        } else {
            return Err(VlcError::Unsupported("CAM interface incompatible".into()));
        }

        Ok(cam)
    }

    // -----------------------------------------------------------------------
    // Transport layer
    // -----------------------------------------------------------------------

    /// Send a TPDU on `slot` (`TPDUSend`).
    pub fn tpdu_send(&mut self, slot: u8, tag: u8, content: &[u8]) -> VlcResult<()> {
        let tcid = slot.wrapping_add(1);
        let mut header = Vec::with_capacity(9);
        header.push(slot);
        header.push(tcid);
        header.push(tag);
        set_length(&mut header, content.len() + 1);
        header.push(tcid);

        if let Err(err) = self.device.write_tpdu(&header, content) {
            self.log("err", format!("cannot write to CAM device: {err}"));
            return Err(err);
        }
        Ok(())
    }

    /// Receive a TPDU on `slot` (`TPDURecv`), returning `(tag, raw_tpdu_bytes)`.
    pub fn tpdu_recv(&mut self, slot: u8) -> VlcResult<(u8, Vec<u8>)> {
        let tcid = slot.wrapping_add(1);
        let data = self.device.read_tpdu(CAM_READ_TIMEOUT_MS)?;

        if data.len() < 5 {
            self.log(
                "err",
                format!("cannot read from CAM device ({} bytes)", data.len()),
            );
            return Err(VlcError::Generic("short TPDU read".into()));
        }

        if data[1] != tcid {
            self.log(
                "err",
                format!(
                    "invalid read from CAM device ({} instead of {})",
                    data[1], tcid
                ),
            );
            return Err(VlcError::Generic("mismatched TCID".into()));
        }

        let tag = data[2];
        let len = data.len();
        let has_data = len >= 4
            && data[len - 4] == T_SB
            && data[len - 3] == 2
            && (data[len - 1] & DATA_INDICATOR) != 0;
        if (slot as usize) < MAX_CI_SLOTS {
            self.tc_has_data[slot as usize] = has_data;
        }

        Ok((tag, data))
    }

    // -----------------------------------------------------------------------
    // Session layer
    // -----------------------------------------------------------------------

    /// Send an SPDU on `session_id` (1-indexed), fragmenting into TPDUs (`SPDUSend`).
    pub fn spdu_send(&mut self, session_id: usize, data: &[u8]) -> VlcResult<()> {
        if session_id == 0 || session_id > MAX_SESSIONS {
            return Err(VlcError::InvalidArg("invalid session_id".into()));
        }
        let slot = self.sessions[session_id - 1].slot;

        let mut spdu = Vec::with_capacity(4 + data.len());
        spdu.push(ST_SESSION_NUMBER);
        spdu.push(0x02);
        spdu.push((session_id >> 8) as u8);
        spdu.push((session_id & 0xff) as u8);
        spdu.extend_from_slice(data);

        let mut offset = 0usize;
        while offset < spdu.len() {
            let remaining = spdu.len() - offset;
            if remaining > MAX_TPDU_DATA {
                let chunk = &spdu[offset..offset + MAX_TPDU_DATA];
                if let Err(err) = self.tpdu_send(slot, T_DATA_MORE, chunk) {
                    self.log(
                        "err",
                        format!("couldn't send TPDU on session {session_id}"),
                    );
                    return Err(err);
                }
                offset += MAX_TPDU_DATA;
            } else {
                let chunk = &spdu[offset..];
                if let Err(err) = self.tpdu_send(slot, T_DATA_LAST, chunk) {
                    self.log(
                        "err",
                        format!("couldn't send TPDU on session {session_id}"),
                    );
                    return Err(err);
                }
                offset = spdu.len();
            }

            let (tag, _) = self.tpdu_recv(slot)?;
            if tag != T_SB {
                self.log(
                    "err",
                    format!("couldn't recv TPDU on session {session_id}"),
                );
                return Err(VlcError::Generic("expected T_SB".into()));
            }
        }

        Ok(())
    }

    fn dispatch_session_open(&mut self, session_id: usize, resource_id: u32) {
        match resource_id {
            RI_RESOURCE_MANAGER => self.resource_manager_open(session_id),
            RI_APPLICATION_INFORMATION => self.application_information_open(session_id),
            RI_CONDITIONAL_ACCESS_SUPPORT => self.conditional_access_open(session_id),
            RI_DATE_TIME => self.date_time_open(session_id),
            RI_MMI => self.mmi_open(session_id),
            _ => {
                self.log("err", format!("unknown resource id (0x{resource_id:x})"));
                self.sessions[session_id - 1].resource_id = 0;
                self.sessions[session_id - 1].data = SessionData::None;
            }
        }
    }

    /// Handle `ST_OPEN_SESSION_REQUEST` (`SessionOpen`).
    pub fn session_open(&mut self, slot: u8, spdu: &[u8]) {
        if spdu.len() < 6 {
            return;
        }
        let Ok(resource_id) = resource_id_to_u32(&spdu[2..6]) else {
            return;
        };

        let Some(idx) = self.sessions.iter().position(|s| s.resource_id == 0) else {
            self.log("err", "too many sessions !");
            return;
        };
        let session_id = idx + 1;

        self.sessions[idx].slot = slot;
        self.sessions[idx].resource_id = resource_id;
        self.sessions[idx].data = SessionData::None;

        let status = match resource_id {
            RI_RESOURCE_MANAGER
            | RI_APPLICATION_INFORMATION
            | RI_CONDITIONAL_ACCESS_SUPPORT
            | RI_DATE_TIME
            | RI_MMI => SS_OK,
            _ => SS_NOT_ALLOCATED,
        };

        let response = [
            ST_OPEN_SESSION_RESPONSE,
            0x07,
            status,
            spdu[2],
            spdu[3],
            spdu[4],
            spdu[5],
            (session_id >> 8) as u8,
            (session_id & 0xff) as u8,
        ];

        if self.tpdu_send(slot, T_DATA_LAST, &response).is_err() {
            self.log(
                "err",
                format!("SessionOpen: couldn't send TPDU on slot {slot}"),
            );
            return;
        }
        if self.tpdu_recv(slot).is_err() {
            self.log(
                "err",
                format!("SessionOpen: couldn't recv TPDU on slot {slot}"),
            );
            return;
        }

        self.dispatch_session_open(session_id, resource_id);
    }

    /// Handle `ST_CREATE_SESSION_RESPONSE` (`SessionCreateResponse`).
    pub fn session_create_response(&mut self, _slot: u8, spdu: &[u8]) {
        if spdu.len() < 9 {
            return;
        }
        let status = spdu[2];
        let Ok(resource_id) = resource_id_to_u32(&spdu[3..7]) else {
            return;
        };
        let session_id = ((spdu[7] as usize) << 8) | (spdu[8] as usize);
        if session_id == 0 || session_id > MAX_SESSIONS {
            return;
        }

        if status != SS_OK {
            self.log(
                "err",
                format!(
                    "SessionCreateResponse: failed to open session {session_id} resource=0x{resource_id:x} status=0x{status:x}"
                ),
            );
            self.sessions[session_id - 1].resource_id = 0;
            self.sessions[session_id - 1].data = SessionData::None;
            return;
        }

        self.dispatch_session_open(session_id, resource_id);
    }

    /// Send `ST_CLOSE_SESSION_REQUEST` (`SessionSendClose`).
    pub fn session_send_close(&mut self, session_id: usize) {
        if session_id == 0 || session_id > MAX_SESSIONS {
            return;
        }
        let slot = self.sessions[session_id - 1].slot;
        let response = [
            ST_CLOSE_SESSION_REQUEST,
            0x02,
            (session_id >> 8) as u8,
            (session_id & 0xff) as u8,
        ];

        if self.tpdu_send(slot, T_DATA_LAST, &response).is_err() {
            self.log(
                "err",
                format!("SessionSendClose: couldn't send TPDU on slot {slot}"),
            );
            return;
        }
        if self.tpdu_recv(slot).is_err() {
            self.log(
                "err",
                format!("SessionSendClose: couldn't recv TPDU on slot {slot}"),
            );
        }
    }

    fn close_session_state(&mut self, session_id: usize) {
        if session_id == 0 || session_id > MAX_SESSIONS {
            return;
        }
        let slot = self.sessions[session_id - 1].slot as usize;
        match self.sessions[session_id - 1].data {
            SessionData::ConditionalAccess { .. } => {
                self.log(
                    "dbg",
                    format!("closing ConditionalAccess session ({session_id})"),
                );
            }
            SessionData::DateTime(_) => {
                self.log("dbg", format!("closing DateTime session ({session_id})"));
            }
            SessionData::Mmi(_) => {
                self.log("dbg", format!("closing MMI session ({session_id})"));
                if slot < MAX_CI_SLOTS {
                    self.slot_mmi_expected[slot] = false;
                    self.slot_mmi_undisplayed[slot] = true;
                }
            }
            _ => {}
        }
        self.sessions[session_id - 1].resource_id = 0;
        self.sessions[session_id - 1].data = SessionData::None;
    }

    /// Close a session and reply with `ST_CLOSE_SESSION_RESPONSE` (`SessionClose`).
    pub fn session_close(&mut self, session_id: usize) {
        if session_id == 0 || session_id > MAX_SESSIONS {
            return;
        }
        let slot = self.sessions[session_id - 1].slot;
        self.close_session_state(session_id);

        let response = [
            ST_CLOSE_SESSION_RESPONSE,
            0x03,
            SS_OK,
            (session_id >> 8) as u8,
            (session_id & 0xff) as u8,
        ];
        if self.tpdu_send(slot, T_DATA_LAST, &response).is_err() {
            self.log(
                "err",
                format!("SessionClose: couldn't send TPDU on slot {slot}"),
            );
            return;
        }
        if self.tpdu_recv(slot).is_err() {
            self.log(
                "err",
                format!("SessionClose: couldn't recv TPDU on slot {slot}"),
            );
        }
    }

    /// Dispatch an incoming SPDU (`SPDUHandle`).
    pub fn spdu_handle(&mut self, slot: u8, spdu: &[u8]) {
        if spdu.is_empty() {
            return;
        }

        match spdu[0] {
            ST_SESSION_NUMBER => {
                if spdu.len() <= 4 {
                    return;
                }
                let session_id = ((spdu[2] as usize) << 8) | (spdu[3] as usize);
                if session_id == 0 || session_id > MAX_SESSIONS {
                    return;
                }
                let apdu = &spdu[4..];
                let resource_id = self.sessions[session_id - 1].resource_id;
                match resource_id {
                    RI_RESOURCE_MANAGER => self.resource_manager_handle(session_id, apdu),
                    RI_APPLICATION_INFORMATION => {
                        self.application_information_handle(session_id, apdu)
                    }
                    RI_CONDITIONAL_ACCESS_SUPPORT => {
                        self.conditional_access_handle(session_id, apdu)
                    }
                    RI_DATE_TIME => self.date_time_handle(session_id, apdu),
                    RI_MMI => self.mmi_handle(session_id, apdu),
                    _ => {}
                }
            }
            ST_OPEN_SESSION_REQUEST => {
                if spdu.len() != 6 || spdu[1] != 0x04 {
                    return;
                }
                self.session_open(slot, spdu);
            }
            ST_CREATE_SESSION_RESPONSE => {
                if spdu.len() != 9 || spdu[1] != 0x07 {
                    return;
                }
                self.session_create_response(slot, spdu);
            }
            ST_CLOSE_SESSION_REQUEST => {
                if spdu.len() != 4 || spdu[1] != 0x02 {
                    return;
                }
                let session_id = ((spdu[2] as usize) << 8) | (spdu[3] as usize);
                self.session_close(session_id);
            }
            ST_CLOSE_SESSION_RESPONSE => {
                if spdu.len() != 5 || spdu[1] != 0x03 {
                    return;
                }
                let session_id = ((spdu[3] as usize) << 8) | (spdu[4] as usize);
                if spdu[2] != 0 {
                    self.log(
                        "err",
                        format!("closing a session which is not allocated ({session_id})"),
                    );
                } else {
                    self.close_session_state(session_id);
                }
            }
            other => {
                self.log("err", format!("unexpected tag in SPDUHandle ({other:x})"));
            }
        }
    }

    // -----------------------------------------------------------------------
    // Application layer
    // -----------------------------------------------------------------------

    /// Send an APDU (`APDUSend`).
    pub fn apdu_send(&mut self, session_id: usize, tag: u32, data: &[u8]) -> VlcResult<()> {
        let mut apdu = Vec::with_capacity(data.len() + 12);
        apdu.push((tag >> 16) as u8);
        apdu.push(((tag >> 8) & 0xff) as u8);
        apdu.push((tag & 0xff) as u8);
        set_length(&mut apdu, data.len());
        apdu.extend_from_slice(data);

        if self.ca_type == CA_CI_LINK {
            self.spdu_send(session_id, &apdu)
        } else {
            let msg_len = if data.is_empty() { 3 } else { apdu.len() };
            if apdu.len() > 256 {
                self.log("err", "CAM: apdu overflow");
                return Err(VlcError::InvalidArg("CAM apdu overflow".into()));
            }
            self.device.send_msg(&apdu[..msg_len])
        }
    }

    // -----------------------------------------------------------------------
    // Resource Manager
    // -----------------------------------------------------------------------

    fn resource_manager_handle(&mut self, session_id: usize, apdu: &[u8]) {
        let tag = apdu_get_tag(apdu);
        match tag {
            AOT_PROFILE_ENQ => {
                let resources = [
                    RI_RESOURCE_MANAGER,
                    RI_APPLICATION_INFORMATION,
                    RI_CONDITIONAL_ACCESS_SUPPORT,
                    RI_DATE_TIME,
                    RI_MMI,
                ];
                let mut buf = Vec::with_capacity(resources.len() * 4);
                for r in resources {
                    buf.extend_from_slice(&r.to_be_bytes());
                }
                let _ = self.apdu_send(session_id, AOT_PROFILE, &buf);
            }
            AOT_PROFILE => {
                let _ = self.apdu_send(session_id, AOT_PROFILE_CHANGE, &[]);
            }
            _ => {
                self.log(
                    "err",
                    format!("unexpected tag in ResourceManagerHandle (0x{tag:x})"),
                );
            }
        }
    }

    fn resource_manager_open(&mut self, session_id: usize) {
        self.log(
            "dbg",
            format!("opening ResourceManager session ({session_id})"),
        );
        self.sessions[session_id - 1].data = SessionData::ResourceManager;
        let _ = self.apdu_send(session_id, AOT_PROFILE_ENQ, &[]);
    }

    // -----------------------------------------------------------------------
    // Application Information
    // -----------------------------------------------------------------------

    fn application_information_enter_menu(&mut self, session_id: usize) {
        let slot = self.sessions[session_id - 1].slot as usize;
        self.log("dbg", format!("entering MMI menus on session {session_id}"));
        let _ = self.apdu_send(session_id, AOT_ENTER_MENU, &[]);
        if slot < MAX_CI_SLOTS {
            self.slot_mmi_expected[slot] = true;
        }
    }

    fn application_information_handle(&mut self, session_id: usize, apdu: &[u8]) {
        let tag = apdu_get_tag(apdu);
        match tag {
            AOT_APPLICATION_INFO => {
                let Ok((body, _)) = apdu_get_length(apdu) else {
                    return;
                };
                if body.len() < 6 {
                    return;
                }
                let app_type = body[0];
                let manufacturer = u16::from_be_bytes([body[1], body[2]]);
                let code = u16::from_be_bytes([body[3], body[4]]);
                let Ok((str_len, hdr_len)) = get_length(&body[5..]) else {
                    return;
                };
                let str_start = 5 + hdr_len;
                let str_end = str_start.saturating_add(str_len).min(body.len());
                let name = String::from_utf8_lossy(&body[str_start..str_end]).into_owned();

                self.log(
                    "info",
                    format!("CAM: {name}, {app_type:02X}, {manufacturer:04X}, {code:04X}"),
                );
                self.sessions[session_id - 1].data = SessionData::ApplicationInformation(Some(
                    ApplicationInfo {
                        app_type,
                        manufacturer,
                        code,
                        name,
                    },
                ));
            }
            _ => {
                self.log(
                    "err",
                    format!("unexpected tag in ApplicationInformationHandle (0x{tag:x})"),
                );
            }
        }
    }

    fn application_information_open(&mut self, session_id: usize) {
        self.log(
            "dbg",
            format!("opening ApplicationInformation session ({session_id})"),
        );
        self.sessions[session_id - 1].data = SessionData::ApplicationInformation(None);
        let _ = self.apdu_send(session_id, AOT_APPLICATION_INFO_ENQ, &[]);
    }

    // -----------------------------------------------------------------------
    // Conditional Access
    // -----------------------------------------------------------------------

    fn build_capmt_for_session(
        &mut self,
        session_id: usize,
        info: &CapmtInfo,
        list_mgt: u8,
        cmd: u8,
    ) -> Option<Vec<u8>> {
        let (system_ids, allow_all) = match &self.sessions[session_id - 1].data {
            SessionData::ConditionalAccess {
                system_ids,
                allow_all_ids,
            } => (system_ids, *allow_all_ids),
            _ => return None,
        };

        match build_capmt(info, Some(system_ids), allow_all, list_mgt, cmd) {
            Ok(Some(buf)) => Some(buf),
            Ok(None) => {
                self.log(
                    "warn",
                    format!(
                        "no compatible scrambling system for SID {} on session {}",
                        info.program_number, session_id
                    ),
                );
                None
            }
            Err(err) => {
                self.log("err", format!("CAPMTBuild error: {err}"));
                None
            }
        }
    }

    fn capmt_first(&mut self, session_id: usize, info: &CapmtInfo) {
        self.log(
            "dbg",
            format!(
                "adding first CAPMT for SID {} on session {}",
                info.program_number, session_id
            ),
        );
        if let Some(capmt) = self.build_capmt_for_session(
            session_id,
            info,
            CAPMT_LIST_MGMT_ONLY,
            CAPMT_CMD_OK_DESCRAMBLING,
        ) {
            let _ = self.apdu_send(session_id, AOT_CA_PMT, &capmt);
        }
    }

    fn capmt_add(&mut self, session_id: usize, info: &CapmtInfo) {
        if self.selected_program_count >= CAM_PROG_MAX {
            self.log(
                "warn",
                format!(
                    "Not adding CAPMT for SID {}, too many programs",
                    info.program_number
                ),
            );
            return;
        }
        self.selected_program_count += 1;
        if self.selected_program_count == 1 {
            self.capmt_first(session_id, info);
            return;
        }

        self.log(
            "dbg",
            format!(
                "adding CAPMT for SID {} on session {}",
                info.program_number, session_id
            ),
        );
        if let Some(capmt) = self.build_capmt_for_session(
            session_id,
            info,
            CAPMT_LIST_MGMT_ADD,
            CAPMT_CMD_OK_DESCRAMBLING,
        ) {
            let _ = self.apdu_send(session_id, AOT_CA_PMT, &capmt);
        }
    }

    fn capmt_update(&mut self, session_id: usize, info: &CapmtInfo) {
        self.log(
            "dbg",
            format!(
                "updating CAPMT for SID {} on session {}",
                info.program_number, session_id
            ),
        );
        if let Some(capmt) = self.build_capmt_for_session(
            session_id,
            info,
            CAPMT_LIST_MGMT_UPDATE,
            CAPMT_CMD_OK_DESCRAMBLING,
        ) {
            let _ = self.apdu_send(session_id, AOT_CA_PMT, &capmt);
        }
    }

    fn capmt_delete(&mut self, session_id: usize, info: &CapmtInfo) {
        if self.selected_program_count > 0 {
            self.selected_program_count -= 1;
        }
        self.log(
            "dbg",
            format!(
                "deleting CAPMT for SID {} on session {}",
                info.program_number, session_id
            ),
        );
        if let Some(capmt) = self.build_capmt_for_session(
            session_id,
            info,
            CAPMT_LIST_MGMT_UPDATE,
            CAPMT_CMD_NOT_SELECTED,
        ) {
            let _ = self.apdu_send(session_id, AOT_CA_PMT, &capmt);
        }
    }

    fn conditional_access_handle(&mut self, session_id: usize, apdu: &[u8]) {
        let tag = apdu_get_tag(apdu);
        match tag {
            AOT_CA_INFO => {
                let Ok((body, _)) = apdu_get_length(apdu) else {
                    return;
                };
                self.log("dbg", "CA system IDs supported by the application :");
                let count = (body.len() / 2).min(MAX_CASYSTEM_IDS);
                let mut ids = Vec::with_capacity(count);
                for chunk in body.chunks_exact(2).take(count) {
                    let id = u16::from_be_bytes([chunk[0], chunk[1]]);
                    self.log("dbg", format!("- 0x{id:x}"));
                    ids.push(id);
                }

                self.sessions[session_id - 1].data = SessionData::ConditionalAccess {
                    system_ids: SystemIds { ids },
                    allow_all_ids: false,
                };

                let programs: Vec<CapmtInfo> = self
                    .selected_programs
                    .iter()
                    .filter_map(|p| p.clone())
                    .collect();
                for prog in &programs {
                    self.capmt_add(session_id, prog);
                }
            }
            _ => {
                self.log(
                    "err",
                    format!("unexpected tag in ConditionalAccessHandle (0x{tag:x})"),
                );
            }
        }
    }

    fn conditional_access_open(&mut self, session_id: usize) {
        self.log(
            "dbg",
            format!("opening ConditionalAccess session ({session_id})"),
        );
        self.sessions[session_id - 1].data = SessionData::ConditionalAccess {
            system_ids: SystemIds::default(),
            allow_all_ids: false,
        };
        let _ = self.apdu_send(session_id, AOT_CA_INFO_ENQ, &[]);
    }

    // -----------------------------------------------------------------------
    // Date Time
    // -----------------------------------------------------------------------

    fn date_time_send(&mut self, session_id: usize) {
        let (unix_secs, gmtoff_secs) = self.device.current_time_utc();
        let payload = encode_date_time_payload(unix_secs, gmtoff_secs);
        let _ = self.apdu_send(session_id, AOT_DATE_TIME, &payload);
        let now = self.device.now_ticks();
        if let SessionData::DateTime(ref mut dt) = self.sessions[session_id - 1].data {
            dt.last_sent = now;
        }
    }

    fn date_time_handle(&mut self, session_id: usize, apdu: &[u8]) {
        let tag = apdu_get_tag(apdu);
        match tag {
            AOT_DATE_TIME_ENQ => {
                let Ok((body, _)) = apdu_get_length(apdu) else {
                    return;
                };
                let interval = if let Some(&val) = body.first() {
                    self.log("dbg", format!("DateTimeHandle : interval set to {val}"));
                    val
                } else {
                    0
                };
                if let SessionData::DateTime(ref mut dt) = self.sessions[session_id - 1].data {
                    dt.interval_sec = interval;
                }
                self.date_time_send(session_id);
            }
            _ => {
                self.log(
                    "err",
                    format!("unexpected tag in DateTimeHandle (0x{tag:x})"),
                );
            }
        }
    }

    fn date_time_manage(&mut self, session_id: usize) {
        let (interval_sec, last_sent) = match self.sessions[session_id - 1].data {
            SessionData::DateTime(dt) => (dt.interval_sec, dt.last_sent),
            _ => return,
        };
        if interval_sec > 0
            && self.device.now_ticks() > last_sent + vlc_tick_from_sec(interval_sec as i64)
        {
            self.date_time_send(session_id);
        }
    }

    fn date_time_open(&mut self, session_id: usize) {
        self.log("dbg", format!("opening DateTime session ({session_id})"));
        self.sessions[session_id - 1].data = SessionData::DateTime(DateTimeState::default());
        self.date_time_send(session_id);
    }

    // -----------------------------------------------------------------------
    // MMI
    // -----------------------------------------------------------------------

    fn mmi_display_reply(&mut self, session_id: usize) {
        let response = [DRI_MMI_MODE_ACK, MM_HIGH_LEVEL];
        let _ = self.apdu_send(session_id, AOT_DISPLAY_REPLY, &response);
        self.log(
            "dbg",
            format!("sending DisplayReply on session ({session_id})"),
        );
    }

    fn mmi_get_text(&mut self, slice: &mut &[u8]) -> String {
        let tag = apdu_get_tag(slice);
        if tag != AOT_TEXT_LAST {
            self.log("err", format!("unexpected text tag: {tag:06x}"));
            *slice = &[];
            return String::new();
        }
        let Ok((body, consumed)) = apdu_get_length(slice) else {
            *slice = &[];
            return String::new();
        };
        *slice = &slice[consumed..];
        decode_dvb_text(body)
    }

    fn mmi_handle_enq(&mut self, session_id: usize, apdu: &[u8]) {
        let slot = self.sessions[session_id - 1].slot as usize;
        let Ok((body, _)) = apdu_get_length(apdu) else {
            return;
        };
        if body.len() < 2 {
            return;
        }
        let blind = (body[0] & EF_BLIND) != 0;
        // Skip answer_text_length byte (body[1]) as in upstream `d += 2`.
        let text = String::from_utf8_lossy(&body[2..]).into_owned();
        self.log(
            "dbg",
            format!(
                "MMI enq: {text}{}",
                if blind { " (blind)" } else { "" }
            ),
        );

        self.sessions[session_id - 1].data = SessionData::Mmi(MmiObject::Enq { blind, text });
        if slot < MAX_CI_SLOTS {
            self.slot_mmi_expected[slot] = false;
            self.slot_mmi_undisplayed[slot] = true;
        }
    }

    fn mmi_handle_menu(&mut self, session_id: usize, tag: u32, apdu: &[u8]) {
        let slot = self.sessions[session_id - 1].slot as usize;
        let Ok((mut body, _)) = apdu_get_length(apdu) else {
            return;
        };

        let mut title = String::new();
        let mut subtitle = String::new();
        let mut bottom = String::new();
        let mut choices = Vec::new();

        if !body.is_empty() {
            body = &body[1..]; // skip choice_nb
            if !body.is_empty() {
                title = self.mmi_get_text(&mut body);
                self.log("dbg", format!("MMI title: {title}"));
            }
            if !body.is_empty() {
                subtitle = self.mmi_get_text(&mut body);
                self.log("dbg", format!("MMI subtitle: {subtitle}"));
            }
            if !body.is_empty() {
                bottom = self.mmi_get_text(&mut body);
                self.log("dbg", format!("MMI bottom: {bottom}"));
            }
            while !body.is_empty() {
                let choice = self.mmi_get_text(&mut body);
                self.log("dbg", format!("MMI choice: {choice}"));
                choices.push(choice);
            }
        }

        let mmi = if tag == AOT_MENU_LAST {
            MmiObject::Menu {
                title,
                subtitle,
                bottom,
                choices,
            }
        } else {
            MmiObject::List {
                title,
                subtitle,
                bottom,
                choices,
            }
        };

        self.sessions[session_id - 1].data = SessionData::Mmi(mmi);
        if slot < MAX_CI_SLOTS {
            self.slot_mmi_expected[slot] = false;
            self.slot_mmi_undisplayed[slot] = true;
        }
    }

    fn mmi_handle(&mut self, session_id: usize, apdu: &[u8]) {
        let tag = apdu_get_tag(apdu);
        match tag {
            AOT_DISPLAY_CONTROL => {
                let Ok((body, _)) = apdu_get_length(apdu) else {
                    return;
                };
                if let Some(&cmd) = body.first() {
                    match cmd {
                        DCC_SET_MMI_MODE => {
                            if body.len() == 2 && body[1] == MM_HIGH_LEVEL {
                                self.mmi_display_reply(session_id);
                            } else if body.len() >= 2 {
                                self.log(
                                    "err",
                                    format!("unsupported MMI mode {:02x}", body[1]),
                                );
                            }
                        }
                        other => {
                            self.log(
                                "err",
                                format!("unsupported display control command {other:02x}"),
                            );
                        }
                    }
                }
            }
            AOT_ENQ => self.mmi_handle_enq(session_id, apdu),
            AOT_LIST_LAST | AOT_MENU_LAST => self.mmi_handle_menu(session_id, tag, apdu),
            AOT_CLOSE_MMI => self.session_send_close(session_id),
            _ => {
                self.log("err", format!("unexpected tag in MMIHandle (0x{tag:x})"));
            }
        }
    }

    fn mmi_open(&mut self, session_id: usize) {
        self.log("dbg", format!("opening MMI session ({session_id})"));
        self.sessions[session_id - 1].data = SessionData::Mmi(MmiObject::None);
    }

    fn mmi_send_object(&mut self, session_id: usize, object: &MmiObject) {
        let slot = self.sessions[session_id - 1].slot as usize;
        match object {
            MmiObject::Answ { ok, answ } => {
                let mut payload = Vec::with_capacity(1 + answ.len());
                payload.push(if *ok { AI_ANSWER } else { AI_CANCEL });
                payload.extend_from_slice(answ.as_bytes());
                let _ = self.apdu_send(session_id, AOT_ANSW, &payload);
            }
            MmiObject::MenuAnsw { choice } => {
                let _ = self.apdu_send(session_id, AOT_MENU_ANSW, &[*choice]);
            }
            other => {
                self.log(
                    "err",
                    format!("unknown MMI object {}", other.object_type()),
                );
                return;
            }
        }
        if slot < MAX_CI_SLOTS {
            self.slot_mmi_expected[slot] = true;
        }
    }

    fn mmi_send_close(&mut self, session_id: usize) {
        let slot = self.sessions[session_id - 1].slot as usize;
        let _ = self.apdu_send(session_id, AOT_CLOSE_MMI, &[]);
        if slot < MAX_CI_SLOTS {
            self.slot_mmi_expected[slot] = true;
        }
    }

    // -----------------------------------------------------------------------
    // Hardware slot initialization & polling
    // -----------------------------------------------------------------------

    /// Open the transport layer for `slot` (`InitSlot`).
    pub fn init_slot(&mut self, slot: u8) -> VlcResult<()> {
        if (slot as usize) >= MAX_CI_SLOTS {
            return Err(VlcError::InvalidArg("slot out of range".into()));
        }
        if self.tpdu_send(slot, T_CREATE_TC, &[]).is_err() {
            self.log(
                "err",
                format!("en50221_Init: couldn't send TPDU on slot {slot}"),
            );
            return Err(VlcError::Generic("InitSlot TPDU send failed".into()));
        }

        for _ in 0..MAX_TC_RETRIES {
            if let Ok((tag, _)) = self.tpdu_recv(slot) {
                if tag == T_CTC_REPLY {
                    self.active_slot[slot as usize] = true;
                    break;
                }
            }
            if self.tpdu_send(slot, T_CREATE_TC, &[]).is_err() {
                self.log(
                    "err",
                    format!("en50221_Init: couldn't send TPDU on slot {slot}"),
                );
            }
        }

        if self.active_slot[slot as usize] {
            self.timeout = vlc_tick_from_ms(100);
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }

    /// Poll the CAM for TPDUs and manage periodic session state (`en50221_Poll`).
    pub fn poll(&mut self) {
        match self.ca_type {
            CA_CI_LINK => {
                if self.device.now_ticks() <= self.next_event {
                    return;
                }
            }
            CA_CI => return,
            _ => return,
        }

        for slot in 0..self.nb_slots {
            let sinfo = match self.device.get_slot_info(slot as u32) {
                Ok(info) => info,
                Err(_) => {
                    self.log(
                        "err",
                        format!("en50221_Poll: couldn't get info on slot {slot}"),
                    );
                    continue;
                }
            };

            if (sinfo.flags & CA_CI_MODULE_READY) == 0 {
                if self.active_slot[slot] {
                    self.log(
                        "dbg",
                        format!("en50221_Poll: slot {slot} has been removed"),
                    );
                    self.active_slot[slot] = false;
                    self.slot_mmi_expected[slot] = false;
                    self.slot_mmi_undisplayed[slot] = false;

                    for session_id in 1..=MAX_SESSIONS {
                        if self.sessions[session_id - 1].resource_id != 0
                            && self.sessions[session_id - 1].slot as usize == slot
                        {
                            self.close_session_state(session_id);
                        }
                    }
                }
                continue;
            } else if !self.active_slot[slot] {
                let _ = self.init_slot(slot as u8);
                if !self.active_slot[slot] {
                    self.log("dbg", format!("en50221_Poll: resetting slot {slot}"));
                    if self.device.reset_slot(slot as u32).is_err() {
                        self.log(
                            "err",
                            format!("en50221_Poll: couldn't reset slot {slot}"),
                        );
                    }
                    continue;
                }
                self.log("dbg", format!("en50221_Poll: slot {slot} is active"));
            }

            if !self.tc_has_data[slot] {
                if self.tpdu_send(slot as u8, T_DATA_LAST, &[]).is_err() {
                    self.log(
                        "err",
                        format!("en50221_Poll: couldn't send TPDU on slot {slot}"),
                    );
                    continue;
                }
                if self.tpdu_recv(slot as u8).is_err() {
                    self.log(
                        "err",
                        format!("en50221_Poll: couldn't recv TPDU on slot {slot}"),
                    );
                    continue;
                }
            }

            while self.tc_has_data[slot] {
                if self.tpdu_send(slot as u8, T_RCV, &[]).is_err() {
                    self.log(
                        "err",
                        format!("en50221_Poll: couldn't send TPDU on slot {slot}"),
                    );
                    continue;
                }
                let Ok((tag, tpdu)) = self.tpdu_recv(slot as u8) else {
                    self.log(
                        "err",
                        format!("en50221_Poll: couldn't recv TPDU on slot {slot}"),
                    );
                    continue;
                };

                if tpdu.len() <= 3 {
                    continue;
                }
                let Ok((session_size, hdr_len)) = get_length(&tpdu[3..]) else {
                    continue;
                };
                if session_size <= 1 {
                    continue;
                }
                let start = 3 + hdr_len + 1;
                let end = start.saturating_add(session_size - 1);
                if end > tpdu.len() {
                    continue;
                }

                if tag != T_DATA_LAST {
                    self.log(
                        "err",
                        "en50221_Poll: fragmented TPDU not supported",
                    );
                    break;
                }

                let spdu = tpdu[start..end].to_vec();
                self.spdu_handle(slot as u8, &spdu);
            }
        }

        for session_id in 1..=MAX_SESSIONS {
            if self.sessions[session_id - 1].resource_id == RI_DATE_TIME {
                self.date_time_manage(session_id);
            }
        }

        self.next_event = self.device.now_ticks() + self.timeout;
    }

    // -----------------------------------------------------------------------
    // CAPMT selection (`en50221_SetCAPMT`)
    // -----------------------------------------------------------------------

    /// Register, update, or remove a program CAPMT (`en50221_SetCAPMT`).
    pub fn set_capmt(&mut self, info: &CapmtInfo) -> VlcResult<()> {
        let mut is_update = false;
        let needs_descrambling = info.needs_descrambling();
        let mut old_info: Option<CapmtInfo> = None;

        for slot in &mut self.selected_programs {
            let matches = slot
                .as_ref()
                .is_some_and(|p| p.program_number == info.program_number);
            if matches {
                is_update = true;
                if !needs_descrambling {
                    old_info = slot.take();
                } else {
                    *slot = Some(info.clone());
                }
                break;
            }
        }

        if !is_update && needs_descrambling {
            for slot in &mut self.selected_programs {
                if slot.is_none() {
                    *slot = Some(info.clone());
                    break;
                }
            }
        }

        if is_update || needs_descrambling {
            for session_id in 1..=MAX_SESSIONS {
                if self.sessions[session_id - 1].resource_id == RI_CONDITIONAL_ACCESS_SUPPORT {
                    if is_update && needs_descrambling {
                        self.capmt_update(session_id, info);
                    } else if is_update {
                        if let Some(ref old) = old_info {
                            self.capmt_delete(session_id, old);
                        }
                    } else {
                        self.capmt_add(session_id, info);
                    }
                }
            }
        }

        Ok(())
    }

    // -----------------------------------------------------------------------
    // MMI & HTTP Status helpers (`en50221_OpenMMI`, `en50221_Status`, etc.)
    // -----------------------------------------------------------------------

    /// Open an MMI menu on `slot` (`en50221_OpenMMI`).
    pub fn open_mmi(&mut self, slot: u8) -> VlcResult<()> {
        if (self.ca_type & CA_CI_LINK) == 0 {
            self.log("err", "MMI menu not supported");
            return Err(VlcError::Unsupported("MMI menu not supported".into()));
        }

        for session_id in 1..=MAX_SESSIONS {
            let s = &self.sessions[session_id - 1];
            if s.resource_id == RI_MMI && s.slot == slot {
                self.log(
                    "dbg",
                    format!("MMI menu is already opened on slot {slot} (session={session_id})"),
                );
                return Ok(());
            }
        }

        for session_id in 1..=MAX_SESSIONS {
            let s = &self.sessions[session_id - 1];
            if s.resource_id == RI_APPLICATION_INFORMATION && s.slot == slot {
                self.application_information_enter_menu(session_id);
                return Ok(());
            }
        }

        self.log(
            "err",
            format!("no application information on slot {slot}"),
        );
        Err(VlcError::NotFound("no application information on slot".into()))
    }

    /// Close an MMI menu session on `slot` (`en50221_CloseMMI`).
    pub fn close_mmi(&mut self, slot: u8) -> VlcResult<()> {
        if (self.ca_type & CA_CI_LINK) == 0 {
            self.log("err", "MMI menu not supported");
            return Err(VlcError::Unsupported("MMI menu not supported".into()));
        }

        for session_id in 1..=MAX_SESSIONS {
            let s = &self.sessions[session_id - 1];
            if s.resource_id == RI_MMI && s.slot == slot {
                self.mmi_send_close(session_id);
                return Ok(());
            }
        }

        self.log(
            "warn",
            format!("closing a non-existing MMI session on slot {slot}"),
        );
        Err(VlcError::NotFound("no MMI session on slot".into()))
    }

    /// Borrow the active `MmiObject` for `slot` (`en50221_GetMMIObject`).
    pub fn get_mmi_object(&self, slot: u8) -> Option<&MmiObject> {
        if (slot as usize) >= MAX_CI_SLOTS || self.slot_mmi_expected[slot as usize] {
            return None;
        }
        for s in &self.sessions {
            if s.resource_id == RI_MMI && s.slot == slot {
                if let SessionData::Mmi(ref mmi) = s.data {
                    return Some(mmi);
                }
            }
        }
        None
    }

    /// Send an `MmiObject` response to `slot` (`en50221_SendMMIObject`).
    pub fn send_mmi_object(&mut self, slot: u8, object: &MmiObject) {
        for session_id in 1..=MAX_SESSIONS {
            let s = &self.sessions[session_id - 1];
            if s.resource_id == RI_MMI && s.slot == slot {
                self.mmi_send_object(session_id, object);
                return;
            }
        }
        self.log("err", "SendMMIObject when no MMI session is opened !");
    }

    /// Handle an optional HTTP MMI query and render HTML status (`en50221_Status`).
    pub fn status(&mut self, mut request: Option<&str>) -> Option<String> {
        if let Some(req) = request {
            if !req.is_empty() {
                for slot in 0..self.nb_slots {
                    if self.slot_mmi_undisplayed[slot] {
                        request = None;
                        self.log(
                            "dbg",
                            "ignoring user request because of a new MMI object",
                        );
                        break;
                    }
                }
            }
        }

        if let Some(req) = request {
            if !req.is_empty() {
                let Some((slot_str, _)) = http_extract_value(req, "slot") else {
                    return Some("invalid request parameter\n".to_string());
                };
                let slot = slot_str.parse::<u8>().unwrap_or(0);

                if http_extract_value(req, "open").is_some() {
                    let _ = self.open_mmi(slot);
                    return None;
                }
                if http_extract_value(req, "close").is_some() {
                    let _ = self.close_mmi(slot);
                    return None;
                }

                let ok = http_extract_value(req, "cancel").is_none();
                let Some((req_type, _)) = http_extract_value(req, "type") else {
                    return Some("invalid request parameter\n".to_string());
                };

                let mmi_object = if req_type == "enq" {
                    if !ok {
                        MmiObject::Answ {
                            ok: false,
                            answ: String::new(),
                        }
                    } else {
                        let Some((answ, _)) = http_extract_value(req, "answ") else {
                            return Some("invalid request parameter\n".to_string());
                        };
                        MmiObject::Answ { ok: true, answ }
                    }
                } else {
                    let choice = if !ok {
                        0
                    } else if let Some((choice_str, _)) = http_extract_value(req, "choice") {
                        choice_str.parse::<u8>().unwrap_or(0)
                    } else {
                        0
                    };
                    MmiObject::MenuAnsw { choice }
                };

                self.send_mmi_object(slot, &mmi_object);
                return None;
            }
        }

        for slot in 0..self.nb_slots {
            if self.slot_mmi_expected[slot] {
                return None;
            }
        }

        let mut out = String::new();
        let caps = match self.device.get_caps() {
            Ok(c) => c,
            Err(err) => {
                let _ = writeln!(out, "ioctl(CA_GET_CAP) failed: {err}");
                return Some(out);
            }
        };

        let _ = write!(
            out,
            "CA interface with {} {}, type:\n<table>",
            caps.slot_num,
            if caps.slot_num == 1 { "slot" } else { "slots" }
        );
        for (bit, label) in [
            (CA_CI, "CI high level interface"),
            (CA_CI_LINK, "CI link layer level interface"),
            (CA_CI_PHYS, "CI physical layer level interface (not supported)"),
            (CA_DESCR, "built-in descrambler"),
            (CA_SC, "simple smartcard interface"),
        ] {
            if (caps.slot_type & bit) != 0 {
                let _ = writeln!(out, "<tr><td>{label}</td></tr>");
            }
        }

        let _ = write!(
            out,
            "</table>{} available {}\n<table>",
            caps.descr_num,
            if caps.descr_num == 1 {
                "descrambler (key)"
            } else {
                "descramblers (keys)"
            }
        );
        for (bit, label) in [(CA_ECD, "ECD"), (CA_NDS, "NDS"), (CA_DSS, "DSS")] {
            if (caps.descr_type & bit) != 0 {
                let _ = write!(out, "<tr><td>{label}</td></tr>");
            }
        }
        out.push_str("</table>");

        for slot in 0..self.nb_slots {
            self.slot_mmi_undisplayed[slot] = false;
            let _ = write!(out, "<p>CA slot #{slot}: ");
            let sinfo = match self.device.get_slot_info(slot as u32) {
                Ok(info) => info,
                Err(err) => {
                    let _ = writeln!(out, "ioctl(CA_GET_SLOT_INFO) failed: {err}<br>");
                    continue;
                }
            };

            for (bit, label) in [
                (CA_CI, "high level, "),
                (CA_CI_LINK, "link layer level, "),
                (CA_CI_PHYS, "physical layer level, "),
            ] {
                if (sinfo.slot_type & bit) != 0 {
                    out.push_str(label);
                }
            }

            if (sinfo.flags & CA_CI_MODULE_READY) != 0 {
                let mmi = self.get_mmi_object(slot as u8).cloned();
                out.push_str("module present and ready<p>\n");
                out.push_str("<form action=index.html method=get>\n");
                let _ = writeln!(out, "<input type=hidden name=slot value=\"{slot}\">");

                match mmi {
                    None => {
                        out.push_str(
                            "<input type=submit name=open value=\"Open session\">\n",
                        );
                    }
                    Some(obj) => {
                        match obj {
                            MmiObject::Enq { blind, text } => {
                                out.push_str("<input type=hidden name=type value=enq>\n");
                                let _ = writeln!(
                                    out,
                                    "<table border=1><tr><th>{text}</th></tr>"
                                );
                                let _ = writeln!(
                                    out,
                                    "<tr><td><input type={} name=answ></td></tr>",
                                    if blind { "password" } else { "text" }
                                );
                            }
                            MmiObject::Menu {
                                title,
                                subtitle,
                                bottom,
                                choices,
                            } => {
                                out.push_str("<input type=hidden name=type value=menu>\n");
                                let _ = writeln!(
                                    out,
                                    "<table border=1><tr><th>{title}</th></tr>"
                                );
                                let _ = writeln!(out, "<tr><td>{subtitle}</td></tr><tr><td>");
                                for (idx, choice) in choices.iter().enumerate() {
                                    let _ = writeln!(
                                        out,
                                        "<input type=radio name=choice value=\"{}\">{choice}<br>",
                                        idx + 1
                                    );
                                }
                                let _ = writeln!(out, "</td></tr><tr><td>{bottom}</td></tr>");
                            }
                            MmiObject::List {
                                title,
                                subtitle,
                                bottom,
                                choices,
                            } => {
                                out.push_str("<input type=hidden name=type value=menu>\n");
                                out.push_str("<input type=hidden name=choice value=0>\n");
                                let _ = writeln!(
                                    out,
                                    "<table border=1><tr><th>{title}</th></tr>"
                                );
                                let _ = writeln!(out, "<tr><td>{subtitle}</td></tr><tr><td>");
                                for choice in &choices {
                                    let _ = writeln!(out, "{choice}<br>");
                                }
                                let _ = writeln!(out, "</td></tr><tr><td>{bottom}</td></tr>");
                            }
                            _ => {
                                out.push_str(
                                    "<table><tr><th>Unknown MMI object type</th></tr>\n",
                                );
                            }
                        }
                        out.push_str(
                            "</table><p><input type=submit name=ok value=\"OK\">\n",
                        );
                        out.push_str("<input type=submit name=cancel value=\"Cancel\">\n");
                        out.push_str(
                            "<input type=submit name=close value=\"Close Session\">\n",
                        );
                    }
                }
                out.push_str("</form>\n");
            } else if (sinfo.flags & CA_CI_MODULE_PRESENT) != 0 {
                out.push_str("module present, not ready<br>\n");
            } else {
                out.push_str("module not present<br>\n");
            }
        }

        Some(out)
    }

    /// Tear down all active programs and sessions (`en50221_End`).
    pub fn end(mut self) {
        for slot in &mut self.selected_programs {
            *slot = None;
        }
        for session_id in 1..=MAX_SESSIONS {
            if self.sessions[session_id - 1].resource_id != 0 {
                self.close_session_state(session_id);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Top-level procedural entry points matching `en50221.h`
// ---------------------------------------------------------------------------

pub fn en50221_init<D: CiDevice>(device: D) -> VlcResult<Cam<D>> {
    Cam::init(device)
}

pub fn en50221_poll<D: CiDevice>(cam: &mut Cam<D>) {
    cam.poll();
}

pub fn en50221_set_capmt<D: CiDevice>(cam: &mut Cam<D>, info: &CapmtInfo) -> VlcResult<()> {
    cam.set_capmt(info)
}

pub fn en50221_status<D: CiDevice>(cam: &mut Cam<D>, request: Option<&str>) -> Option<String> {
    cam.status(request)
}

pub fn en50221_end<D: CiDevice>(cam: Cam<D>) {
    cam.end();
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockCiDevice {
        caps: CaCaps,
        slot_info: CaSlotInfo,
        now: VlcTick,
        rx_tpdus: VecDeque<Vec<u8>>,
        tx_tpdus: Vec<Vec<u8>>,
    }

    impl MockCiDevice {
        fn new_link() -> Self {
            Self {
                caps: CaCaps {
                    slot_num: 1,
                    slot_type: CA_CI_LINK,
                    descr_num: 2,
                    descr_type: CA_ECD,
                },
                slot_info: CaSlotInfo {
                    num: 0,
                    slot_type: CA_CI_LINK,
                    flags: CA_CI_MODULE_PRESENT | CA_CI_MODULE_READY,
                },
                now: vlc_tick_from_ms(1_000),
                rx_tpdus: VecDeque::new(),
                tx_tpdus: Vec::new(),
            }
        }
    }

    impl CiDevice for MockCiDevice {
        fn get_caps(&mut self) -> VlcResult<CaCaps> {
            Ok(self.caps)
        }

        fn get_slot_info(&mut self, slot: u32) -> VlcResult<CaSlotInfo> {
            let mut info = self.slot_info;
            info.num = slot;
            Ok(info)
        }

        fn reset_slot(&mut self, _slot: u32) -> VlcResult<()> {
            Ok(())
        }

        fn send_msg(&mut self, msg: &[u8]) -> VlcResult<()> {
            self.tx_tpdus.push(msg.to_vec());
            Ok(())
        }

        fn get_msg(&mut self) -> VlcResult<Vec<u8>> {
            Ok(vec![0; 16])
        }

        fn write_tpdu(&mut self, header: &[u8], payload: &[u8]) -> VlcResult<()> {
            let mut pkt = Vec::with_capacity(header.len() + payload.len());
            pkt.extend_from_slice(header);
            pkt.extend_from_slice(payload);
            self.tx_tpdus.push(pkt);
            Ok(())
        }

        fn read_tpdu(&mut self, _timeout_ms: u64) -> VlcResult<Vec<u8>> {
            self.rx_tpdus.pop_front().ok_or(VlcError::Timeout)
        }

        fn now_ticks(&self) -> VlcTick {
            self.now
        }
    }

    #[test]
    fn length_encode_decode_roundtrip() {
        for len in [0usize, 1, 127, 128, 255, 256, 65_535, 65_536, 0x0102_0304] {
            let mut encoded = Vec::new();
            set_length(&mut encoded, len);
            let (decoded, consumed) = get_length(&encoded).expect("valid length");
            assert_eq!(decoded, len);
            assert_eq!(consumed, encoded.len());
        }
        assert!(get_length(&[]).is_err());
        assert!(get_length(&[SIZE_INDICATOR | 2, 0x01]).is_err());
    }

    #[test]
    fn capmt_build_filters_ca_systems() {
        let mut info = CapmtInfo::new(3, 0x0401);
        // Supported CA system 0x0100, ECM PID 0x1234
        info.add_ca_descriptor(&[0x01, 0x00, 0xF2, 0x34]).unwrap();
        // Unsupported CA system 0x0500, ECM PID 0x1555
        info.add_ca_descriptor(&[0x05, 0x00, 0xF5, 0x55]).unwrap();

        let es = info.add_es(0x1B, 0x0101);
        es.add_ca_descriptor(&[0x01, 0x00, 0xE2, 0x00]).unwrap();

        assert!(info.needs_descrambling());

        let ids = SystemIds { ids: vec![0x0100] };
        let built = build_capmt(
            &info,
            Some(&ids),
            false,
            CAPMT_LIST_MGMT_ONLY,
            CAPMT_CMD_OK_DESCRAMBLING,
        )
        .expect("no descriptor error")
        .expect("matching CA system");

        // Header: list_mgt=0x03, sid=0x0401, version=(3<<1)|1=0x07, prog_info_len=7 (1+6)
        assert_eq!(&built[..7], &[0x03, 0x04, 0x01, 0x07, 0x00, 0x07, 0x01]);
        // Only the 0x0100 program descriptor (6 bytes) followed by ES entry
        assert_eq!(&built[7..13], &[0x09, 0x04, 0x01, 0x00, 0xF2, 0x34]);
        assert_eq!(&built[13..19], &[0x1B, 0x01, 0x01, 0x00, 0x07, 0x01]);
        assert_eq!(&built[19..25], &[0x09, 0x04, 0x01, 0x00, 0xE2, 0x00]);
        assert_eq!(built.len(), 25);

        let no_match = build_capmt(
            &info,
            Some(&SystemIds { ids: vec![0x0B00] }),
            false,
            CAPMT_LIST_MGMT_ONLY,
            CAPMT_CMD_OK_DESCRAMBLING,
        )
        .unwrap();
        assert!(no_match.is_none());
    }

    #[test]
    fn date_time_mjd_and_bcd_encoding() {
        // 1993-10-13 12:34:56 UTC, +02:00 offset -> MJD 49273 (0xC079)
        // Unix timestamp for 1993-10-13T12:34:56Z = 750515696
        let payload = encode_date_time_payload(750_515_696, 7200);
        assert_eq!(payload[0..2], 49_273u16.to_be_bytes());
        assert_eq!(payload[2], 0x12);
        assert_eq!(payload[3], 0x34);
        assert_eq!(payload[4], 0x56);
        assert_eq!(payload[5..7], 120i16.to_be_bytes());
    }

    #[test]
    fn session_open_resource_manager_and_mmi_poll() {
        let mut dev = MockCiDevice::new_link();
        // 1) T_CTC_REPLY for InitSlot
        dev.rx_tpdus.push_back(vec![0x00, 0x01, T_CTC_REPLY, 0x01, 0x01]);
        // 2) T_SB with DATA_INDICATOR for initial poll
        dev.rx_tpdus.push_back(vec![
            0x00,
            0x01,
            T_SB,
            0x02,
            0x01,
            DATA_INDICATOR,
        ]);
        // 3) T_RCV response carrying ST_OPEN_SESSION_REQUEST for RI_RESOURCE_MANAGER, no more data
        dev.rx_tpdus.push_back(vec![
            0x00,
            0x01,
            T_DATA_LAST,
            0x07, // length = 1 + 6
            0x01, // TCID
            ST_OPEN_SESSION_REQUEST,
            0x04,
            0x00,
            0x01,
            0x00,
            0x41,
            T_SB,
            0x02,
            0x01,
            0x00,
        ]);
        // 4) T_SB ack after ST_OPEN_SESSION_RESPONSE
        dev.rx_tpdus
            .push_back(vec![0x00, 0x01, T_SB, 0x02, 0x01, 0x00]);
        // 5) T_SB ack after ResourceManagerOpen -> AOT_PROFILE_ENQ
        dev.rx_tpdus
            .push_back(vec![0x00, 0x01, T_SB, 0x02, 0x01, 0x00]);

        let mut cam = en50221_init(dev).expect("init link CAM");
        en50221_poll(&mut cam);

        assert!(cam.active_slot[0]);
        assert_eq!(cam.sessions[0].resource_id, RI_RESOURCE_MANAGER);
        assert_eq!(cam.sessions[0].data, SessionData::ResourceManager);
        // Verify ST_OPEN_SESSION_RESPONSE and AOT_PROFILE_ENQ were transmitted
        assert!(cam.device.tx_tpdus.iter().any(|p| p.ends_with(&[
            ST_OPEN_SESSION_RESPONSE,
            0x07,
            SS_OK,
            0x00,
            0x01,
            0x00,
            0x41,
            0x00,
            0x01
        ])));
        assert!(cam.device.tx_tpdus.iter().any(|p| {
            p.ends_with(&[ST_SESSION_NUMBER, 0x02, 0x00, 0x01, 0x9F, 0x80, 0x10, 0x00])
        }));
    }

    #[test]
    fn http_extract_value_and_mmi_menu_parse() {
        let query = "slot=0&type=menu&choice=2";
        assert_eq!(http_extract_value(query, "slot").unwrap().0, "0");
        assert_eq!(http_extract_value(query, "choice").unwrap().0, "2");
        assert!(http_extract_value(query, "cancel").is_none());

        let dev = MockCiDevice::new_link();
        let mut cam = en50221_init(dev).expect("init link CAM");
        cam.sessions[0] = En50221Session {
            slot: 0,
            resource_id: RI_MMI,
            data: SessionData::Mmi(MmiObject::None),
        };

        // Construct AOT_MENU_LAST with title "CAM Menu", subtitle "Sub", bottom "Exit", 1 choice "Info"
        let mut menu_body = vec![0x01]; // choice_nb
        for txt in ["CAM Menu", "Sub", "Exit", "Info"] {
            menu_body.push(0x9F);
            menu_body.push(0x88);
            menu_body.push(0x03); // AOT_TEXT_LAST
            set_length(&mut menu_body, txt.len());
            menu_body.extend_from_slice(txt.as_bytes());
        }
        let mut spdu = vec![ST_SESSION_NUMBER, 0x02, 0x00, 0x01, 0x9F, 0x88, 0x09];
        set_length(&mut spdu, menu_body.len());
        spdu.extend_from_slice(&menu_body);

        cam.spdu_handle(0, &spdu);

        let mmi = cam.get_mmi_object(0).expect("MMI object present");
        assert_eq!(
            mmi,
            &MmiObject::Menu {
                title: "CAM Menu".to_string(),
                subtitle: "Sub".to_string(),
                bottom: "Exit".to_string(),
                choices: vec!["Info".to_string()],
            }
        );
    }
}
