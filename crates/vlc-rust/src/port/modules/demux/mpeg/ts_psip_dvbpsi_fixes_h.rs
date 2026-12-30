//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psip_dvbpsi_fixes.h`.
//!
//! TS demux broken/missing libdvbpsi ATSC PSIP (STT/ETT) table decoding fixes.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2016 - VideoLAN Authors
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//!   GNU General Public License (GPL-2.0-or-later).

use crate::prelude::*;

/// ATSC Extended Text Table (ETT) table identifier (`ATSC_ETT_TABLE_ID`).
pub const ATSC_ETT_TABLE_ID: u8 = 0xCC;

/// ATSC System Time Table (STT) table identifier (`ATSC_STT_TABLE_ID`).
pub const ATSC_STT_TABLE_ID: u8 = 0xCD;

/// Minimum payload length in bytes required for an ATSC STT section.
pub const ATSC_STT_MIN_PAYLOAD_LEN: usize = 8;

/// Minimum payload length in bytes required for an ATSC ETT section.
pub const ATSC_ETT_MIN_PAYLOAD_LEN: usize = 6;

/// Minimal pure-Rust representation of `dvbpsi_psi_section_t` carrying the PSI
/// section header fields and payload slice needed by the PSIP fixes decoder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DvbpsiPsiSection {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub number: u8,
    pub last_number: u8,
    pub payload: Vec<u8>,
}

impl DvbpsiPsiSection {
    /// Constructs a PSI section from header extension/version metadata and raw payload bytes.
    pub fn from_payload(table_id: u8, extension: u16, version: u8, payload: Vec<u8>) -> Self {
        Self {
            table_id,
            extension,
            version,
            current_next: true,
            number: 0,
            last_number: 0,
            payload,
        }
    }
}

/// Decoded ATSC System Time Table (`dvbpsi_atsc_stt_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DvbpsiAtscStt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub current_next: bool,
    pub system_time: u32,
    pub gps_utc_offset: u8,
    pub daylight_savings: u16,
}

/// Decoded ATSC Extended Text Table (`dvbpsi_atsc_ett_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvbpsiAtscEtt {
    pub table_id: u8,
    pub extension: u16,
    pub version: u8,
    pub protocol_version: u8,
    pub etm_id: u32,
    pub current_next: bool,
    pub etm_data: Vec<u8>,
}

/// Upstream C type alias for `dvbpsi_psi_section_t`.
#[allow(non_camel_case_types)]
pub type dvbpsi_psi_section_t = DvbpsiPsiSection;

/// Upstream C type alias for `dvbpsi_atsc_stt_t`.
#[allow(non_camel_case_types)]
pub type dvbpsi_atsc_stt_t = DvbpsiAtscStt;

/// Upstream C type alias for `dvbpsi_atsc_ett_t`.
#[allow(non_camel_case_types)]
pub type dvbpsi_atsc_ett_t = DvbpsiAtscEtt;

/// Trait interface matching the PSIP STT/ETT decoder declarations in
/// `modules/demux/mpeg/ts_psip_dvbpsi_fixes.h`.
pub trait PsipDvbpsiFixes {
    fn decode_stt(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscStt>;
    fn decode_ett(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscEtt>;
}

/// Default implementation of [`PsipDvbpsiFixes`].
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultPsipDvbpsiFixes;

impl PsipDvbpsiFixes for DefaultPsipDvbpsiFixes {
    fn decode_stt(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscStt> {
        dvb_plague_stt_decode(section)
    }

    fn decode_ett(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscEtt> {
        dvb_plague_ett_decode(section)
    }
}

/// Decodes an ATSC System Time Table (STT) section directly from its PSI payload.
///
/// Mirrors `DVBPlague_STT_Decode`, bypassing libdvbpsi's fixed-version table
/// deduplication. Returns `None` when the section payload has fewer than 8 bytes.
pub fn dvb_plague_stt_decode(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscStt> {
    try_dvb_plague_stt_decode(section).ok()
}

/// Checked variant of [`dvb_plague_stt_decode`] returning a [`VlcResult`].
pub fn try_dvb_plague_stt_decode(section: &DvbpsiPsiSection) -> VlcResult<DvbpsiAtscStt> {
    let payload = &section.payload;
    if payload.len() < ATSC_STT_MIN_PAYLOAD_LEN {
        return Err(VlcError::InvalidArg(format!(
            "ATSC STT payload too short: {} bytes (expected >= {})",
            payload.len(),
            ATSC_STT_MIN_PAYLOAD_LEN
        )));
    }

    let system_time = u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]);
    let gps_utc_offset = payload[5];
    let daylight_savings = u16::from_be_bytes([payload[6], payload[7]]);

    Ok(DvbpsiAtscStt {
        table_id: ATSC_STT_TABLE_ID,
        extension: 0x00,
        version: 0x00,
        current_next: true,
        system_time,
        gps_utc_offset,
        daylight_savings,
    })
}

/// Decodes an ATSC Extended Text Table (ETT) section directly from its PSI payload.
///
/// Mirrors `DVBPlague_ETT_Decode`. Returns `None` when the payload has fewer than
/// 6 bytes or `protocol_version` (`payload[0]`) is not `0x00`.
pub fn dvb_plague_ett_decode(section: &DvbpsiPsiSection) -> Option<DvbpsiAtscEtt> {
    try_dvb_plague_ett_decode(section).ok()
}

/// Checked variant of [`dvb_plague_ett_decode`] returning a [`VlcResult`].
pub fn try_dvb_plague_ett_decode(section: &DvbpsiPsiSection) -> VlcResult<DvbpsiAtscEtt> {
    let payload = &section.payload;
    if payload.len() < ATSC_ETT_MIN_PAYLOAD_LEN {
        return Err(VlcError::InvalidArg(format!(
            "ATSC ETT payload too short: {} bytes (expected >= {})",
            payload.len(),
            ATSC_ETT_MIN_PAYLOAD_LEN
        )));
    }
    if payload[0] != 0x00 {
        return Err(VlcError::InvalidArg(format!(
            "unsupported ATSC ETT protocol_version: 0x{:02x}",
            payload[0]
        )));
    }

    let etm_id = u32::from_be_bytes([payload[1], payload[2], payload[3], payload[4]]);
    let etm_data = payload[5..].to_vec();

    Ok(DvbpsiAtscEtt {
        table_id: ATSC_ETT_TABLE_ID,
        extension: section.extension,
        version: section.version,
        protocol_version: 0x00,
        etm_id,
        current_next: true,
        etm_data,
    })
}

/// Upstream C symbol wrapper for `DVBPlague_STT_Decode`.
#[allow(non_snake_case)]
pub fn DVBPlague_STT_Decode(p_section: &dvbpsi_psi_section_t) -> Option<dvbpsi_atsc_stt_t> {
    dvb_plague_stt_decode(p_section)
}

/// Upstream C symbol wrapper for `DVBPlague_ETT_Decode`.
#[allow(non_snake_case)]
pub fn DVBPlague_ETT_Decode(p_section: &dvbpsi_psi_section_t) -> Option<dvbpsi_atsc_ett_t> {
    dvb_plague_ett_decode(p_section)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stt_decode_valid_and_short_payload() {
        let payload = vec![
            0x00, // protocol_version
            0x4A, 0x3B, 0x2C, 0x1D, // system_time (big-endian)
            0x12, // gps_utc_offset = 18
            0xA5, 0x5A, // daylight_savings (big-endian)
        ];
        let section = DvbpsiPsiSection::from_payload(ATSC_STT_TABLE_ID, 0x1234, 0x07, payload);
        let stt = dvb_plague_stt_decode(&section).expect("valid 8-byte STT should decode");

        assert_eq!(stt.table_id, ATSC_STT_TABLE_ID);
        assert_eq!(stt.extension, 0x00);
        assert_eq!(stt.version, 0x00);
        assert!(stt.current_next);
        assert_eq!(stt.system_time, 0x4A3B_2C1D);
        assert_eq!(stt.gps_utc_offset, 0x12);
        assert_eq!(stt.daylight_savings, 0xA55A);

        let short = DvbpsiPsiSection::from_payload(ATSC_STT_TABLE_ID, 0, 0, vec![0; 7]);
        assert!(dvb_plague_stt_decode(&short).is_none());
        assert!(matches!(
            try_dvb_plague_stt_decode(&short),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn ett_decode_valid_extracts_header_and_etm_data() {
        let payload = vec![
            0x00, // protocol_version == 0
            0xDE, 0xAD, 0xBE, 0xEF, // etm_id
            0x01, 0x65, 0x6E, 0x67, // multiple_string_structure bytes
        ];
        let section = DvbpsiPsiSection::from_payload(ATSC_ETT_TABLE_ID, 0x0042, 0x15, payload);
        let ett = dvb_plague_ett_decode(&section).expect("valid ETT should decode");

        assert_eq!(ett.table_id, ATSC_ETT_TABLE_ID);
        assert_eq!(ett.extension, 0x0042);
        assert_eq!(ett.version, 0x15);
        assert_eq!(ett.protocol_version, 0x00);
        assert_eq!(ett.etm_id, 0xDEAD_BEEF);
        assert!(ett.current_next);
        assert_eq!(ett.etm_data, vec![0x01, 0x65, 0x6E, 0x67]);
    }

    #[test]
    fn ett_decode_rejects_short_or_nonzero_protocol_version() {
        let short = DvbpsiPsiSection::from_payload(ATSC_ETT_TABLE_ID, 1, 2, vec![0x00, 1, 2, 3, 4]);
        assert!(dvb_plague_ett_decode(&short).is_none());

        let bad_proto =
            DvbpsiPsiSection::from_payload(ATSC_ETT_TABLE_ID, 1, 2, vec![0x01, 0, 0, 0, 1, 0xFF]);
        assert!(dvb_plague_ett_decode(&bad_proto).is_none());
        assert!(matches!(
            try_dvb_plague_ett_decode(&bad_proto),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn c_symbol_wrappers_and_trait_match_rust_api() {
        let stt_sec = DvbpsiPsiSection::from_payload(
            ATSC_STT_TABLE_ID,
            0,
            0,
            vec![0x00, 0x00, 0x00, 0x01, 0x02, 0x11, 0x00, 0x03],
        );
        let ett_sec = DvbpsiPsiSection::from_payload(
            ATSC_ETT_TABLE_ID,
            0x100,
            0x03,
            vec![0x00, 0x11, 0x22, 0x33, 0x44, 0xAA],
        );

        assert_eq!(
            DVBPlague_STT_Decode(&stt_sec),
            DefaultPsipDvbpsiFixes::decode_stt(&stt_sec)
        );
        assert_eq!(
            DVBPlague_ETT_Decode(&ett_sec),
            DefaultPsipDvbpsiFixes::decode_ett(&ett_sec)
        );
    }
}
