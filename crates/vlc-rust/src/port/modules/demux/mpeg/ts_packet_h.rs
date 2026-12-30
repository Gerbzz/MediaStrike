//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_packet.h`.
//!
//! Upstream copyright & license provenance:
//! - Source: `modules/demux/mpeg/ts_packet.h` (MPEG-TS packet headers)
//! - Copyright (C) 2025 - VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::VlcFrame;

/// Standard MPEG-TS packet length (188 bytes).
pub const TS_PACKET_SIZE_188: usize = 188;
/// MPEG-TS packet length with 4-byte M2TS/TTS timestamp prefix (192 bytes).
pub const TS_PACKET_SIZE_192: usize = 192;
/// MPEG-TS packet length with 16-byte Reed-Solomon FEC trailer (204 bytes).
pub const TS_PACKET_SIZE_204: usize = 204;
/// Maximum supported MPEG-TS packet length in bytes.
pub const TS_PACKET_SIZE_MAX: usize = 204;
/// Fixed MPEG-TS packet header size in bytes.
pub const TS_HEADER_SIZE: usize = 4;

/// 90 kHz MPEG-TS/PS timestamp type (`ts_90khz_t` from `timestamps.h`).
pub type Ts90Khz = i64;

/// Sentinel representing an invalid or absent 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Returns the packet payload slice (`AS_BUF(pkt)` -> `pkt->p_buffer, pkt->i_buffer`).
#[inline]
pub fn as_buf(pkt: &VlcFrame) -> &[u8] {
    &pkt.data
}

/// Computes the combined size in bytes of the 4-byte TS header and any
/// adaptation field (`PKTHeaderAndAFSize`).
///
/// If the adaptation-field flag (`0x20` in header byte 3) is set and byte 4 is
/// present, adds `1 + min(p[4], 182)`. Returns `buf.len().min(TS_HEADER_SIZE)`
/// if `buf` is shorter than `TS_HEADER_SIZE`.
#[inline]
pub fn pkt_header_and_af_size_bytes(buf: &[u8]) -> usize {
    if buf.len() < TS_HEADER_SIZE {
        return buf.len();
    }
    let mut size = TS_HEADER_SIZE;
    if (buf[3] & 0x20) != 0 && buf.len() > 4 {
        size += 1 + (buf[4] as usize).min(182);
    }
    size
}

/// Computes the combined size in bytes of the TS header and adaptation field
/// for a `VlcFrame` (`PKTHeaderAndAFSize`).
#[inline]
pub fn pkt_header_and_af_size(pkt: &VlcFrame) -> usize {
    pkt_header_and_af_size_bytes(&pkt.data)
}

/// Extracts the 13-bit Packet Identifier (PID) from a raw TS packet buffer (`PIDGet`).
///
/// Returns `None` if `buf.len() < 3`.
#[inline]
pub fn pid_get_bytes(buf: &[u8]) -> Option<u16> {
    if buf.len() < 3 {
        return None;
    }
    Some((((buf[1] & 0x1f) as u16) << 8) | (buf[2] as u16))
}

/// Extracts the 13-bit Packet Identifier (PID) from a `VlcFrame` (`PIDGet`).
///
/// Returns `None` if `pkt.data.len() < 3`.
#[inline]
pub fn pid_get(pkt: &VlcFrame) -> Option<u16> {
    pid_get_bytes(&pkt.data)
}

/// Extracts the 33-bit 90 kHz Program Clock Reference (PCR) base from a raw TS
/// packet buffer (`GetPCR`).
///
/// Returns [`TS_90KHZ_INVALID`] if the packet is shorter than 12 bytes, does not
/// carry a valid adaptation field (`0b11` with length `<= 182`, or `0b10` with
/// length `== 183`), has adaptation length `< 7`, or lacks the PCR flag (`0x10`).
#[inline]
pub fn get_pcr_bytes(buf: &[u8]) -> Ts90Khz {
    if buf.len() < 12 {
        return TS_90KHZ_INVALID;
    }

    let adaption = buf[3] & 0x30;
    let af_len = buf[4];

    if ((adaption == 0x30 && af_len <= 182) || (adaption == 0x20 && af_len == 183))
        && af_len >= 7
        && (buf[5] & 0x10) != 0
    {
        // PCR base is 33 bits across buf[6..=10].
        ((buf[6] as Ts90Khz) << 25)
            | ((buf[7] as Ts90Khz) << 17)
            | ((buf[8] as Ts90Khz) << 9)
            | ((buf[9] as Ts90Khz) << 1)
            | ((buf[10] as Ts90Khz) >> 7)
    } else {
        TS_90KHZ_INVALID
    }
}

/// Extracts the 33-bit 90 kHz Program Clock Reference (PCR) base from a
/// `VlcFrame` (`GetPCR`).
///
/// Returns [`TS_90KHZ_INVALID`] when no valid PCR is present.
#[inline]
pub fn get_pcr(pkt: &VlcFrame) -> Ts90Khz {
    get_pcr_bytes(&pkt.data)
}

/// Extracts the 33-bit 90 kHz PCR base from a `VlcFrame`, returning `None` when
/// no valid PCR is present.
#[inline]
pub fn get_pcr_checked(pkt: &VlcFrame) -> Option<Ts90Khz> {
    let pcr = get_pcr(pkt);
    if pcr == TS_90KHZ_INVALID {
        None
    } else {
        Some(pcr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_as_buf() {
        assert_eq!(TS_PACKET_SIZE_188, 188);
        assert_eq!(TS_PACKET_SIZE_192, 192);
        assert_eq!(TS_PACKET_SIZE_204, 204);
        assert_eq!(TS_PACKET_SIZE_MAX, 204);
        assert_eq!(TS_HEADER_SIZE, 4);
        assert_eq!(TS_90KHZ_INVALID, -1);

        let pkt = VlcFrame::new(vec![0x47, 0x00, 0x00, 0x10]);
        assert_eq!(as_buf(&pkt), &[0x47, 0x00, 0x00, 0x10]);
    }

    #[test]
    fn test_pkt_header_and_af_size() {
        // Payload-only packet: 4-byte header, no adaptation field.
        let mut pkt = VlcFrame::new(vec![0u8; TS_PACKET_SIZE_188]);
        pkt.data[0] = 0x47;
        pkt.data[3] = 0x10;
        assert_eq!(pkt_header_and_af_size(&pkt), 4);

        // Adaptation field + payload with AF length = 7 -> 4 + 1 + 7 = 12.
        pkt.data[3] = 0x30;
        pkt.data[4] = 7;
        assert_eq!(pkt_header_and_af_size(&pkt), 12);

        // AF length clamped to 182 -> 4 + 1 + 182 = 187.
        pkt.data[4] = 250;
        assert_eq!(pkt_header_and_af_size(&pkt), 187);

        // Short/truncated buffer safety.
        assert_eq!(pkt_header_and_af_size_bytes(&[0x47, 0x00]), 2);
        assert_eq!(pkt_header_and_af_size_bytes(&[0x47, 0x00, 0x00, 0x20]), 4);
    }

    #[test]
    fn test_pid_get() {
        let mut pkt = VlcFrame::new(vec![0x47, 0x41, 0x23, 0x10]);
        assert_eq!(pid_get(&pkt), Some(0x0123));

        // Null packet PID 0x1FFF with upper header flags set.
        pkt.data[1] = 0xFF;
        pkt.data[2] = 0xFF;
        assert_eq!(pid_get(&pkt), Some(0x1FFF));

        // PAT PID 0x0000.
        pkt.data[1] = 0xE0;
        pkt.data[2] = 0x00;
        assert_eq!(pid_get(&pkt), Some(0x0000));

        // Short buffer returns None instead of panicking.
        assert_eq!(pid_get_bytes(&[0x47, 0x00]), None);
    }

    #[test]
    fn test_get_pcr() {
        // Short buffer -> invalid.
        assert_eq!(get_pcr_bytes(&[0u8; 11]), TS_90KHZ_INVALID);

        // Valid adaptation 0b11 (0x30), AF length 7 (<= 182), PCR flag set (0x10),
        // maximum 33-bit PCR = 0x1_FFFF_FFFF.
        let mut pkt = VlcFrame::new(vec![0u8; TS_PACKET_SIZE_188]);
        pkt.data[0] = 0x47;
        pkt.data[3] = 0x30;
        pkt.data[4] = 7;
        pkt.data[5] = 0x10;
        pkt.data[6] = 0xFF;
        pkt.data[7] = 0xFF;
        pkt.data[8] = 0xFF;
        pkt.data[9] = 0xFF;
        pkt.data[10] = 0x80;
        assert_eq!(get_pcr(&pkt), 0x1_FFFF_FFFF);
        assert_eq!(get_pcr_checked(&pkt), Some(0x1_FFFF_FFFF));

        // Valid adaptation 0b10 (0x20) requires af_len == 183.
        pkt.data[3] = 0x20;
        pkt.data[4] = 183;
        pkt.data[6] = 0x00;
        pkt.data[7] = 0x00;
        pkt.data[8] = 0x01;
        pkt.data[9] = 0x5F;
        pkt.data[10] = 0x00;
        // (0x01 << 9) | (0x5F << 1) = 512 + 190 = 702
        assert_eq!(get_pcr(&pkt), 702);

        // 0x20 with af_len != 183 -> invalid.
        pkt.data[4] = 7;
        assert_eq!(get_pcr(&pkt), TS_90KHZ_INVALID);
        assert_eq!(get_pcr_checked(&pkt), None);

        // 0x30 with af_len > 182 -> invalid.
        pkt.data[3] = 0x30;
        pkt.data[4] = 183;
        assert_eq!(get_pcr(&pkt), TS_90KHZ_INVALID);

        // 0x30 with af_len < 7 -> invalid.
        pkt.data[4] = 6;
        assert_eq!(get_pcr(&pkt), TS_90KHZ_INVALID);

        // PCR carry flag cleared -> invalid.
        pkt.data[4] = 7;
        pkt.data[5] = 0x00;
        assert_eq!(get_pcr(&pkt), TS_90KHZ_INVALID);
    }
}
