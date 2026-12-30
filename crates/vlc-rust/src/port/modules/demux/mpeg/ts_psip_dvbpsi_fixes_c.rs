//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psip_dvbpsi_fixes.c`
//! (and matching declarations from `modules/demux/mpeg/ts_psip_dvbpsi_fixes.h`).
//!
//! Broken/missing libdvbpsi ATSC PSIP (STT / ETT) table decoding fixes for the
//! MPEG-TS demuxer.
//!
//! Copyright (C) 2016 - VideoLAN Authors
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) or, at your option, the GNU General Public License
//! v2.0 or later (`GPL-2.0-or-later`).

use crate::prelude::*;

/// ATSC Extended Text Table (ETT) table ID (`ATSC_ETT_TABLE_ID` in `ts_psip.h`).
pub const ATSC_ETT_TABLE_ID: u8 = 0xCC;

/// ATSC System Time Table (STT) table ID (`ATSC_STT_TABLE_ID` in `ts_psip.h`).
pub const ATSC_STT_TABLE_ID: u8 = 0xCD;

/// Raw PSI section container mirroring the fields of `dvbpsi_psi_section_t`
/// consumed by `ts_psip_dvbpsi_fixes.c`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvbpsiPsiSection {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub section_number: u8,
    pub last_section_number: u8,
    pub payload: Vec<u8>,
}

impl DvbpsiPsiSection {
    /// Creates a new PSI section with the given header fields and payload slice.
    pub fn new(
        table_id: u8,
        extension: u16,
        version: u8,
        current_next: bool,
        payload: Vec<u8>,
    ) -> Self {
        Self {
            table_id,
            extension,
            version,
            current_next,
            section_number: 0,
            last_section_number: 0,
            payload,
        }
    }

    /// Returns the payload byte length (`p_payload_end - p_payload_start`).
    pub fn payload_len(&self) -> usize {
        self.payload.len()
    }
}

/// Decoded ATSC System Time Table (`dvbpsi_atsc_stt_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvbpsiAtscStt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub system_time: u32,
    pub gps_utc_offset: u8,
    pub daylight_savings: u16,
}

impl DvbpsiAtscStt {
    /// Allocates and initializes a new STT structure (`dvbpsi_atsc_NewSTT`).
    pub fn new(table_id: u8, extension: u16, version: u8, current_next: bool) -> Self {
        Self {
            table_id,
            extension,
            version,
            current_next,
            system_time: 0,
            gps_utc_offset: 0,
            daylight_savings: 0,
        }
    }
}

/// Decoded ATSC Extended Text Table (`dvbpsi_atsc_ett_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvbpsiAtscEtt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub protocol: u8,
    pub etm_id: u32,
    pub current_next: bool,
    pub etm_length: usize,
    pub etm_data: Vec<u8>,
}

impl DvbpsiAtscEtt {
    /// Allocates and initializes a new ETT structure (`dvbpsi_atsc_NewETT`).
    pub fn new(
        table_id: u8,
        extension: u16,
        version: u8,
        protocol: u8,
        etm_id: u32,
        current_next: bool,
    ) -> Self {
        Self {
            table_id,
            extension,
            version,
            protocol,
            etm_id,
            current_next,
            etm_length: 0,
            etm_data: Vec::new(),
        }
    }
}

/// Reads a big-endian 16-bit unsigned integer (`GetWBE`).
#[inline]
fn get_wbe(bytes: &[u8]) -> Option<u16> {
    let arr: [u8; 2] = bytes.get(..2)?.try_into().ok()?;
    Some(u16::from_be_bytes(arr))
}

/// Reads a big-endian 32-bit unsigned integer (`GetDWBE`).
#[inline]
fn get_dwbe(bytes: &[u8]) -> Option<u32> {
    let arr: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(u32::from_be_bytes(arr))
}

/// Custom STT decoder working around libdvbpsi deduplicating fixed-version STT tables
/// (`DVBPlague_STT_Decode`).
#[allow(non_snake_case)]
pub fn DVBPlague_STT_Decode(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscStt> {
    let payload = &section.payload;
    if payload.len() >= 8 {
        let mut stt = DvbpsiAtscStt::new(ATSC_STT_TABLE_ID, 0x00, 0x00, true);
        stt.system_time = get_dwbe(&payload[1..])?;
        stt.gps_utc_offset = payload[5];
        stt.daylight_savings = get_wbe(&payload[6..])?;
        return Some(stt);
    }

    None
}

/// Custom ETT decoder extracting ETM identifier and extended text message payload
/// (`DVBPlague_ETT_Decode`).
#[allow(non_snake_case)]
pub fn DVBPlague_ETT_Decode(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscEtt> {
    let payload = &section.payload;
    if payload.len() >= 6 && payload[0] == 0x00 {
        let etm_id = get_dwbe(&payload[1..])?;
        let mut ett = DvbpsiAtscEtt::new(
            ATSC_ETT_TABLE_ID,
            section.extension,
            section.version,
            0x00,
            etm_id,
            true,
        );
        let etm_slice = &payload[5..];
        ett.etm_length = etm_slice.len();
        ett.etm_data = etm_slice.to_vec();
        return Some(ett);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stt_decode_valid_payload() {
        let section = DvbpsiPsiSection::new(
            ATSC_STT_TABLE_ID,
            0x0000,
            0x00,
            true,
            vec![
                0x00, // protocol_version
                0x4A, 0x5B, 0x6C, 0x7D, // system_time
                18,   // gps_utc_offset
                0x80, 0x1F, // daylight_savings
                0xAA, 0xBB, // trailing descriptor bytes
            ],
        );

        let stt = DVBPlague_STT_Decode(&section).expect("valid STT payload should decode");
        assert_eq!(stt.table_id, ATSC_STT_TABLE_ID);
        assert_eq!(stt.extension, 0x00);
        assert_eq!(stt.version, 0x00);
        assert!(stt.current_next);
        assert_eq!(stt.system_time, 0x4A5B_6C7D);
        assert_eq!(stt.gps_utc_offset, 18);
        assert_eq!(stt.daylight_savings, 0x801F);
    }

    #[test]
    fn stt_decode_short_payload_returns_none() {
        let empty = DvbpsiPsiSection::new(ATSC_STT_TABLE_ID, 0, 0, true, Vec::new());
        assert_eq!(DVBPlague_STT_Decode(&empty), None);

        let seven_bytes = DvbpsiPsiSection::new(
            ATSC_STT_TABLE_ID,
            0,
            0,
            true,
            vec![0x00, 0x01, 0x02, 0x03, 0x04, 18, 0x80],
        );
        assert_eq!(DVBPlague_STT_Decode(&seven_bytes), None);
    }

    #[test]
    fn ett_decode_valid_payload() {
        let section = DvbpsiPsiSection::new(
            ATSC_ETT_TABLE_ID,
            0x1234,
            0x07,
            false,
            vec![
                0x00, // protocol_version == 0x00
                0xDE, 0xAD, 0xBE, 0xEF, // etm_id
                0x01, 0x65, 0x6E, 0x67, // ETM data bytes
            ],
        );

        let ett = DVBPlague_ETT_Decode(&section).expect("valid ETT payload should decode");
        assert_eq!(ett.table_id, ATSC_ETT_TABLE_ID);
        assert_eq!(ett.extension, 0x1234);
        assert_eq!(ett.version, 0x07);
        assert_eq!(ett.protocol, 0x00);
        assert_eq!(ett.etm_id, 0xDEAD_BEEF);
        assert!(ett.current_next);
        assert_eq!(ett.etm_length, 4);
        assert_eq!(ett.etm_data, vec![0x01, 0x65, 0x6E, 0x67]);
    }

    #[test]
    fn ett_decode_rejects_short_or_nonzero_protocol() {
        let too_short = DvbpsiPsiSection::new(
            ATSC_ETT_TABLE_ID,
            0x0001,
            0x01,
            true,
            vec![0x00, 0x01, 0x02, 0x03, 0x04],
        );
        assert_eq!(DVBPlague_ETT_Decode(&too_short), None);

        let bad_protocol = DvbpsiPsiSection::new(
            ATSC_ETT_TABLE_ID,
            0x0001,
            0x01,
            true,
            vec![0x01, 0x01, 0x02, 0x03, 0x04, 0xFF],
        );
        assert_eq!(DVBPlague_ETT_Decode(&bad_protocol), None);
    }
}
