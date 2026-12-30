//! Pure-Rust port of `videolan/vlc` `modules/codec/scte18.h` (SCTE-18 EAS decoder definitions).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/scte18.h`
//! - Copyright (C) 2016 - VideoLAN Authors
//! - License: LGPL-2.1-or-later (and GPL-2.0-or-later as distributed in VLC)

use crate::prelude::*;

/// MPEG-TS PID carrying SCTE-18 Emergency Alert System SI tables.
pub const SCTE18_SI_BASE_PID: u16 = 0x1FFB;

/// SCTE-18 cable_emergency_alert table_id (`0xD8`).
pub const SCTE18_TABLE_ID: u8 = 0xD8;

/// Human-readable description for the SCTE-18 EAS payload.
pub const SCTE18_DESCRIPTION: &str = "Emergency Alert Messaging for Cable";

/// EAS alert priority level: Test (`0`).
pub const EAS_PRIORITY_TEST: u8 = 0;
/// EAS alert priority level: Low (`3`).
pub const EAS_PRIORITY_LOW: u8 = 3;
/// EAS alert priority level: Medium (`7`).
pub const EAS_PRIORITY_MEDIUM: u8 = 7;
/// EAS alert priority level: High (`11`).
pub const EAS_PRIORITY_HIGH: u8 = 11;
/// EAS alert priority level: Maximum (`15`).
pub const EAS_PRIORITY_MAX: u8 = 15;

/// Standard SCTE-18 EAS alert priority levels defined in `modules/codec/scte18.h`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum EasPriority {
    Test = EAS_PRIORITY_TEST,
    Low = EAS_PRIORITY_LOW,
    Medium = EAS_PRIORITY_MEDIUM,
    High = EAS_PRIORITY_HIGH,
    Max = EAS_PRIORITY_MAX,
}

impl EasPriority {
    /// Returns the raw 4-bit SCTE-18 priority value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts an exact SCTE-18 priority level discriminant into `EasPriority`.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            EAS_PRIORITY_TEST => Some(Self::Test),
            EAS_PRIORITY_LOW => Some(Self::Low),
            EAS_PRIORITY_MEDIUM => Some(Self::Medium),
            EAS_PRIORITY_HIGH => Some(Self::High),
            EAS_PRIORITY_MAX => Some(Self::Max),
            _ => None,
        }
    }
}

impl TryFrom<u8> for EasPriority {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown SCTE-18 EAS priority value: {value}"))
        })
    }
}

/// Extracts the 4-bit EAS alert priority (`0..=15`) from a raw SCTE-18 section buffer
/// without performing a full decode.
///
/// Mirrors `scte18_get_EAS_priority` in `modules/codec/scte18.h`, returning `None`
/// if `buffer` is too short or has a non-zero protocol version byte (`buffer[0] != 0`).
pub fn scte18_get_eas_priority(buffer: &[u8]) -> Option<u8> {
    if buffer.len() < 17 || buffer[0] != 0 {
        return None;
    }

    let mut offset: usize = 6;
    let eas_code_len = buffer[offset] as usize;
    offset = offset.checked_add(eas_code_len + 1)?;
    if offset >= buffer.len() {
        return None;
    }

    let noa_len = buffer[offset] as usize;
    offset = offset.checked_add(noa_len + 1)?;
    offset = offset.checked_add(1 + 4 + 2 + 1)?;
    if offset >= buffer.len() {
        return None;
    }

    Some(buffer[offset] & 0x0f)
}

/// Parses the 4-bit EAS alert priority (`0..=15`) from a raw SCTE-18 buffer,
/// returning `VlcError::InvalidArg` when the header is malformed or truncated.
pub fn scte18_parse_eas_priority(buffer: &[u8]) -> VlcResult<u8> {
    scte18_get_eas_priority(buffer).ok_or_else(|| {
        VlcError::InvalidArg("invalid or truncated SCTE-18 EAS section buffer".to_string())
    })
}

/// C-compatible wrapper mirroring `scte18_get_EAS_priority(const uint8_t *, size_t)`.
///
/// Returns `-1` on invalid/truncated input, or the 4-bit priority value (`0..=15`).
#[allow(non_snake_case)]
pub fn scte18_get_EAS_priority(buffer: &[u8]) -> i32 {
    match scte18_get_eas_priority(buffer) {
        Some(priority) => i32::from(priority),
        None => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_scte18_section(eas_code: &[u8], noa_text: &[u8], priority_byte: u8) -> Vec<u8> {
        let mut buf = vec![0u8; 6];
        buf.push(eas_code.len() as u8);
        buf.extend_from_slice(eas_code);
        buf.push(noa_text.len() as u8);
        buf.extend_from_slice(noa_text);
        buf.extend_from_slice(&[0u8; 1 + 4 + 2 + 1]);
        buf.push(priority_byte);
        buf
    }

    #[test]
    fn test_constants_and_priority_enum() {
        assert_eq!(SCTE18_SI_BASE_PID, 0x1FFB);
        assert_eq!(SCTE18_TABLE_ID, 0xD8);
        assert_eq!(SCTE18_DESCRIPTION, "Emergency Alert Messaging for Cable");

        assert_eq!(EasPriority::Test.as_u8(), EAS_PRIORITY_TEST);
        assert_eq!(EasPriority::Low.as_u8(), EAS_PRIORITY_LOW);
        assert_eq!(EasPriority::Medium.as_u8(), EAS_PRIORITY_MEDIUM);
        assert_eq!(EasPriority::High.as_u8(), EAS_PRIORITY_HIGH);
        assert_eq!(EasPriority::Max.as_u8(), EAS_PRIORITY_MAX);

        assert_eq!(EasPriority::try_from(11), Ok(EasPriority::High));
        assert!(EasPriority::try_from(2).is_err());
    }

    #[test]
    fn test_get_eas_priority_valid_with_strings() {
        // Upper nibble bits must be masked off (`0xA0 | 0x0B` -> `11`).
        let buf = build_scte18_section(b"TOR", b"Tornado Warning", 0xAB);
        assert_eq!(scte18_get_eas_priority(&buf), Some(EAS_PRIORITY_HIGH));
        assert_eq!(scte18_get_EAS_priority(&buf), 11);
        assert_eq!(scte18_parse_eas_priority(&buf), Ok(11));
    }

    #[test]
    fn test_get_eas_priority_minimum_length_boundary() {
        let min_valid = build_scte18_section(&[], &[], 0xF0 | EAS_PRIORITY_MAX);
        assert_eq!(min_valid.len(), 17);
        assert_eq!(scte18_get_eas_priority(&min_valid), Some(EAS_PRIORITY_MAX));
        assert_eq!(scte18_get_EAS_priority(&min_valid), 15);

        let too_short = &min_valid[..16];
        assert_eq!(scte18_get_eas_priority(too_short), None);
        assert_eq!(scte18_get_EAS_priority(too_short), -1);
    }

    #[test]
    fn test_get_eas_priority_rejects_invalid_and_truncated_buffers() {
        // Non-zero protocol_version (`buffer[0] != 0`).
        let mut bad_version = build_scte18_section(b"EAN", b"National", EAS_PRIORITY_MAX);
        bad_version[0] = 1;
        assert_eq!(scte18_get_eas_priority(&bad_version), None);
        assert_eq!(scte18_get_EAS_priority(&bad_version), -1);
        assert!(scte18_parse_eas_priority(&bad_version).is_err());

        // EAS code length points past buffer end.
        let mut truncated_after_eas = vec![0u8; 17];
        truncated_after_eas[6] = 20;
        assert_eq!(scte18_get_eas_priority(&truncated_after_eas), None);
        assert_eq!(scte18_get_EAS_priority(&truncated_after_eas), -1);

        // Buffer ends right before the priority byte.
        let valid = build_scte18_section(b"SVR", b"Severe", EAS_PRIORITY_MEDIUM);
        let truncated_before_priority = &valid[..valid.len() - 1];
        assert_eq!(scte18_get_eas_priority(truncated_before_priority), None);
        assert_eq!(scte18_get_EAS_priority(truncated_before_priority), -1);
    }
}
