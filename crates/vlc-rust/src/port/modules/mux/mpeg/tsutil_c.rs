//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/tsutil.c` (and `tsutil.h`).
//!
//! Copyright (C) 2001-2005, 2015 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`), or GPL-2.0-or-later where
//! applicable to VLC module distributions.
//!
//! Packetizes PES payload blocks into 188-byte MPEG-2 Transport Stream (TS)
//! packets with sync byte (`0x47`), PUSI bit, 13-bit PID, adaptation field
//! stuffing/discontinuity signaling, and 4-bit continuity counter tracking.

use crate::prelude::*;

/// Fixed size in bytes of an MPEG-2 Transport Stream packet.
pub const TS_PACKET_SIZE: usize = 188;

/// Fixed size in bytes of the mandatory MPEG-2 TS packet header.
pub const TS_HEADER_SIZE: usize = 4;

/// Maximum payload capacity in bytes of a single TS packet without adaptation field.
pub const TS_MAX_PAYLOAD_SIZE: usize = TS_PACKET_SIZE - TS_HEADER_SIZE;

/// MPEG-2 Transport Stream sync byte (`'G'`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Packetizes a sequence of PES byte slices into 188-byte MPEG-TS [`VlcFrame`] packets.
///
/// Mirrors VLC's `PEStoTS` loop over a linked `block_t` chain:
/// - Each element in `pes_packets` starts with `payload_unit_start_indicator` (`0x40`)
///   set on its first TS packet and cleared on continuation TS packets.
/// - `pid` is masked to 13 bits (`0x1fff`).
/// - `continuity_counter` increments modulo 16 for every emitted TS packet.
/// - When the remaining payload in the current PES block is `< 184` bytes, an
///   adaptation field is emitted (`adaptation_field_control = 0b11` / `0x30`). If
///   stuffing exceeds 1 byte, `*discontinuity` is written to the adaptation
///   field's `discontinuity_indicator` bit (`0x80`) and cleared, followed by
///   `0xff` stuffing bytes.
pub fn pes_to_ts_slices<'a, I, F>(
    pes_packets: I,
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
    mut callback: F,
) where
    I: IntoIterator<Item = &'a [u8]>,
    F: FnMut(VlcFrame),
{
    let pid_hi = ((pid >> 8) & 0x1f) as u8;
    let pid_lo = (pid & 0xff) as u8;

    for data in pes_packets {
        let mut offset = 0usize;
        let mut remaining = data.len();
        let mut new_pes = true;

        loop {
            let copy_len = remaining.min(TS_MAX_PAYLOAD_SIZE);
            let has_adaptation_field = remaining < TS_MAX_PAYLOAD_SIZE;

            let mut ts = vec![0u8; TS_PACKET_SIZE];
            ts[0] = TS_SYNC_BYTE;
            ts[1] = (if new_pes { 0x40 } else { 0x00 }) | pid_hi;
            ts[2] = pid_lo;
            ts[3] = (if has_adaptation_field { 0x30 } else { 0x10 })
                | (*continuity_counter & 0x0f);

            new_pes = false;
            *continuity_counter = (*continuity_counter + 1) % 16;

            if has_adaptation_field {
                let stuffing = TS_MAX_PAYLOAD_SIZE - copy_len;
                ts[4] = (stuffing - 1) as u8;
                if stuffing > 1 {
                    ts[5] = if *discontinuity {
                        *discontinuity = false;
                        0x80
                    } else {
                        0x00
                    };
                    ts[6..(TS_HEADER_SIZE + stuffing)].fill(0xff);
                }
            }

            let payload_start = TS_PACKET_SIZE - copy_len;
            ts[payload_start..].copy_from_slice(&data[offset..offset + copy_len]);
            offset += copy_len;
            remaining -= copy_len;

            callback(VlcFrame::new(ts));

            if remaining == 0 {
                break;
            }
        }
    }
}

/// Packetizes a slice of PES [`VlcFrame`] blocks into 188-byte MPEG-TS packets.
pub fn pes_to_ts<F>(
    pes_packets: &[VlcFrame],
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
    callback: F,
) where
    F: FnMut(VlcFrame),
{
    pes_to_ts_slices(
        pes_packets.iter().map(|f| f.data.as_slice()),
        pid,
        discontinuity,
        continuity_counter,
        callback,
    );
}

/// Packetizes an owned sequence of PES [`VlcFrame`] blocks into 188-byte MPEG-TS packets,
/// consuming each PES block as it completes (mirroring `block_Release` in VLC's `PEStoTS`).
pub fn pes_to_ts_frames<I, F>(
    pes_frames: I,
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
    mut callback: F,
) where
    I: IntoIterator<Item = VlcFrame>,
    F: FnMut(VlcFrame),
{
    for frame in pes_frames {
        pes_to_ts_slices(
            std::iter::once(frame.data.as_slice()),
            pid,
            discontinuity,
            continuity_counter,
            &mut callback,
        );
    }
}

/// C-compatible entry point name mirroring `PEStoTS` in `modules/mux/mpeg/tsutil.c`.
#[allow(non_snake_case)]
pub fn PEStoTS<I, F>(
    pes: I,
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
    callback: F,
) where
    I: IntoIterator<Item = VlcFrame>,
    F: FnMut(VlcFrame),
{
    pes_to_ts_frames(pes, pid, discontinuity, continuity_counter, callback);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_184_byte_pes_emits_single_packet_without_adaptation_field() {
        let payload: Vec<u8> = (0..184).map(|i| (i & 0xff) as u8).collect();
        let mut disc = true;
        let mut cc = 14u8;
        let mut out = Vec::new();

        pes_to_ts_slices(
            std::iter::once(payload.as_slice()),
            0x1234,
            &mut disc,
            &mut cc,
            |pkt| out.push(pkt),
        );

        assert_eq!(out.len(), 1);
        let pkt = &out[0].data;
        assert_eq!(pkt.len(), TS_PACKET_SIZE);
        assert_eq!(pkt[0], TS_SYNC_BYTE);
        assert_eq!(pkt[1], 0x40 | 0x12);
        assert_eq!(pkt[2], 0x34);
        assert_eq!(pkt[3], 0x10 | 14);
        assert_eq!(&pkt[4..], payload.as_slice());
        assert_eq!(cc, 15);
        assert!(disc);
    }

    #[test]
    fn multi_packet_pes_sets_pusi_only_on_first_and_wraps_cc_and_clears_discontinuity() {
        let payload: Vec<u8> = (0..300).map(|i| (i % 251) as u8).collect();
        let mut disc = true;
        let mut cc = 15u8;
        let mut out = Vec::new();

        PEStoTS(
            vec![VlcFrame::new(payload.clone())],
            0x0100,
            &mut disc,
            &mut cc,
            |pkt| out.push(pkt),
        );

        assert_eq!(out.len(), 2);

        // Packet 0: 184 bytes payload, PUSI=1, CC=15, no adaptation field.
        let p0 = &out[0].data;
        assert_eq!(p0[0], 0x47);
        assert_eq!(p0[1], 0x41);
        assert_eq!(p0[2], 0x00);
        assert_eq!(p0[3], 0x1f);
        assert_eq!(&p0[4..], &payload[..184]);

        // Packet 1: 116 bytes payload, 68 bytes stuffing, PUSI=0, CC=0, discontinuity=1.
        let p1 = &out[1].data;
        assert_eq!(p1[0], 0x47);
        assert_eq!(p1[1], 0x01);
        assert_eq!(p1[2], 0x00);
        assert_eq!(p1[3], 0x30);
        assert_eq!(p1[4], 67); // stuffing - 1 = (184 - 116) - 1
        assert_eq!(p1[5], 0x80);
        assert!(p1[6..72].iter().all(|&b| b == 0xff));
        assert_eq!(&p1[72..], &payload[184..]);

        assert!(!disc);
        assert_eq!(cc, 1);
    }

    #[test]
    fn single_byte_adaptation_field_for_183_byte_payload_preserves_discontinuity() {
        let payload = vec![0xaa; 183];
        let mut disc = true;
        let mut cc = 3u8;
        let mut out = Vec::new();

        pes_to_ts(
            &[VlcFrame::new(payload.clone())],
            0x0042,
            &mut disc,
            &mut cc,
            |pkt| out.push(pkt),
        );

        assert_eq!(out.len(), 1);
        let pkt = &out[0].data;
        assert_eq!(pkt[3], 0x33);
        assert_eq!(pkt[4], 0x00); // adaptation_field_length = 0 (no flags byte)
        assert_eq!(&pkt[5..], payload.as_slice());
        assert!(disc);
        assert_eq!(cc, 4);
    }

    #[test]
    fn empty_and_chained_pes_blocks_emit_valid_ts_packets() {
        let blocks = vec![VlcFrame::new(Vec::new()), VlcFrame::new(vec![0x5a, 0x5b])];
        let mut disc = false;
        let mut cc = 0u8;
        let mut out = Vec::new();

        pes_to_ts(&blocks, 0x0050, &mut disc, &mut cc, |pkt| out.push(pkt));

        assert_eq!(out.len(), 2);

        // Empty block produces full-stuffing adaptation field packet with PUSI=1.
        let p0 = &out[0].data;
        assert_eq!(p0[1], 0x40);
        assert_eq!(p0[2], 0x50);
        assert_eq!(p0[3], 0x30);
        assert_eq!(p0[4], 183);
        assert_eq!(p0[5], 0x00);
        assert!(p0[6..].iter().all(|&b| b == 0xff));

        // Second block in chain resets PUSI=1.
        let p1 = &out[1].data;
        assert_eq!(p1[1], 0x40);
        assert_eq!(p1[2], 0x50);
        assert_eq!(p1[3], 0x31);
        assert_eq!(p1[4], 181);
        assert_eq!(p1[5], 0x00);
        assert!(p1[6..186].iter().all(|&b| b == 0xff));
        assert_eq!(&p1[186..], &[0x5a, 0x5b]);
        assert_eq!(cc, 2);
    }
}
