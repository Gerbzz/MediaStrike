//! Pure-Rust port of `videolan/vlc` header `modules/mux/mpeg/tsutil.h`
//! (and its associated packetization contract from `modules/mux/mpeg/tsutil.c`).
//!
//! Upstream provenance:
//! - Original file: `modules/mux/mpeg/tsutil.h`
//! - Copyright (C) 2001-2005, 2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Fixed size of an MPEG-2 Transport Stream packet in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// Fixed size of the mandatory MPEG-2 Transport Stream packet header in bytes.
pub const TS_HEADER_SIZE: usize = 4;

/// Maximum payload capacity in a standard 188-byte TS packet without adaptation field.
pub const TS_PAYLOAD_SIZE: usize = TS_PACKET_SIZE - TS_HEADER_SIZE;

/// MPEG-2 Transport Stream packet sync byte (`0x47`, `'G'`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Maximum valid 13-bit MPEG-TS Packet Identifier (`0x1FFF`).
pub const TS_MAX_PID: u16 = 0x1FFF;

/// Modulus for the 4-bit MPEG-TS continuity counter (`0..16`).
pub const TS_CONTINUITY_MOD: u8 = 16;

/// Trait equivalent of upstream `typedef void (*PEStoTSCallback)(void *, block_t *)`.
///
/// Any `FnMut(VlcFrame)` closure automatically implements this trait, replacing the
/// C `(void *p_opaque, pf_callback)` pair with safe Rust ownership.
pub trait PesToTsCallback {
    /// Receives a single 188-byte MPEG-TS packet wrapped in a [`VlcFrame`].
    fn call(&mut self, ts_packet: VlcFrame);
}

impl<F> PesToTsCallback for F
where
    F: FnMut(VlcFrame),
{
    fn call(&mut self, ts_packet: VlcFrame) {
        self(ts_packet);
    }
}

/// Type alias matching upstream `PEStoTSCallback` as a safe borrowed trait-object callback.
#[allow(non_camel_case_types)]
pub type PEStoTSCallback<'a> = &'a mut dyn FnMut(VlcFrame);

/// Safe state container for MPEG-TS PES packetization parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsPacketizerState {
    /// 13-bit MPEG-TS Packet Identifier (`0x0000..=0x1FFF`).
    pub pid: u16,
    /// Pending discontinuity indicator, cleared once emitted in an adaptation field.
    pub discontinuity: bool,
    /// 4-bit rolling continuity counter (`0..15`).
    pub continuity_counter: u8,
}

impl TsPacketizerState {
    /// Creates a new packetizer state for the given 13-bit `pid`.
    pub fn new(pid: u16) -> VlcResult<Self> {
        if pid > TS_MAX_PID {
            return Err(VlcError::InvalidArg(format!(
                "MPEG-TS PID {pid:#06x} exceeds 13-bit maximum {TS_MAX_PID:#06x}"
            )));
        }
        Ok(Self {
            pid,
            discontinuity: false,
            continuity_counter: 0,
        })
    }

    /// Packetizes a slice of PES [`VlcFrame`] packets into 188-byte TS packets.
    pub fn push_pes_chain<C: PesToTsCallback + ?Sized>(
        &mut self,
        pes_chain: &[VlcFrame],
        callback: &mut C,
    ) -> VlcResult<()> {
        pes_to_ts(
            callback,
            pes_chain,
            self.pid,
            &mut self.discontinuity,
            &mut self.continuity_counter,
        )
    }
}

/// Safe pure-Rust equivalent of upstream `PEStoTS`.
///
/// Splits each PES [`VlcFrame`] in `pes_chain` into 188-byte MPEG-TS packets and passes
/// each emitted [`VlcFrame`] to `callback`.
///
/// Header layout per packet:
/// - Byte 0: `0x47` sync byte
/// - Byte 1: `payload_unit_start_indicator` (`0x40` on first packet of each PES) | upper 5 bits of `pid`
/// - Byte 2: lower 8 bits of `pid`
/// - Byte 3: adaptation/payload control (`0x30` if adaptation field present, `0x10` otherwise) | 4-bit continuity counter
///
/// When the remaining PES bytes are fewer than [`TS_PAYLOAD_SIZE`] (184), an adaptation
/// field is inserted to pad the packet to exactly 188 bytes, carrying `*discontinuity`
/// (`0x80` flag) when `stuffing > 1` and clearing `*discontinuity` once written.
pub fn pes_to_ts<C: PesToTsCallback + ?Sized>(
    callback: &mut C,
    pes_chain: &[VlcFrame],
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
) -> VlcResult<()> {
    if pid > TS_MAX_PID {
        return Err(VlcError::InvalidArg(format!(
            "MPEG-TS PID {pid:#06x} exceeds 13-bit maximum {TS_MAX_PID:#06x}"
        )));
    }

    *continuity_counter %= TS_CONTINUITY_MOD;

    for pes in pes_chain {
        let data = pes.data.as_slice();
        let mut offset = 0usize;
        let mut remaining = data.len();
        let mut new_pes = true;

        loop {
            let copy_len = remaining.min(TS_PAYLOAD_SIZE);
            let adaptation_field = remaining < TS_PAYLOAD_SIZE;

            let mut ts = vec![0u8; TS_PACKET_SIZE];
            ts[0] = TS_SYNC_BYTE;
            ts[1] = (if new_pes { 0x40 } else { 0x00 }) | (((pid >> 8) & 0x1f) as u8);
            ts[2] = (pid & 0xff) as u8;
            ts[3] = (if adaptation_field { 0x30 } else { 0x10 }) | (*continuity_counter & 0x0f);

            new_pes = false;
            *continuity_counter = (*continuity_counter + 1) % TS_CONTINUITY_MOD;

            if adaptation_field {
                let stuffing = TS_PAYLOAD_SIZE - copy_len;
                ts[4] = (stuffing - 1) as u8;
                if stuffing > 1 {
                    ts[5] = 0x00;
                    if *discontinuity {
                        ts[5] |= 0x80;
                        *discontinuity = false;
                    }
                    let fill_end = 6 + stuffing - 2;
                    ts[6..fill_end].fill(0xff);
                }
            }

            let payload_start = TS_PACKET_SIZE - copy_len;
            ts[payload_start..TS_PACKET_SIZE].copy_from_slice(&data[offset..offset + copy_len]);
            offset += copy_len;
            remaining -= copy_len;

            callback.call(VlcFrame::new(ts));

            if remaining == 0 {
                break;
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_single_payload_packet_has_pusi_and_no_adaptation_field() {
        let payload: Vec<u8> = (0..TS_PAYLOAD_SIZE as u8).collect();
        let pes = vec![VlcFrame::new(payload.clone())];
        let mut out = Vec::new();
        let mut disc = true;
        let mut cc = 15u8;

        pes_to_ts(&mut |pkt| out.push(pkt), &pes, 0x0101, &mut disc, &mut cc).unwrap();

        assert_eq!(out.len(), 1);
        let pkt = &out[0].data;
        assert_eq!(pkt.len(), TS_PACKET_SIZE);
        assert_eq!(pkt[0], TS_SYNC_BYTE);
        assert_eq!(pkt[1], 0x41);
        assert_eq!(pkt[2], 0x01);
        assert_eq!(pkt[3], 0x1F);
        assert_eq!(&pkt[4..], payload.as_slice());
        assert_eq!(cc, 0);
        // No adaptation field was emitted, so discontinuity stays pending.
        assert!(disc);
    }

    #[test]
    fn multi_packet_pes_sets_adaptation_stuffing_and_clears_discontinuity() {
        let payload: Vec<u8> = (0u8..=200).collect(); // 201 bytes = 184 + 17
        let pes = vec![VlcFrame::new(payload.clone())];
        let mut out = Vec::new();
        let mut disc = true;
        let mut cc = 2u8;

        pes_to_ts(&mut |pkt| out.push(pkt), &pes, 0x0042, &mut disc, &mut cc).unwrap();

        assert_eq!(out.len(), 2);
        // First packet: full payload, PUSI=1, CC=2
        assert_eq!(out[0].data[1], 0x40);
        assert_eq!(out[0].data[2], 0x42);
        assert_eq!(out[0].data[3], 0x12);
        assert_eq!(&out[0].data[4..], &payload[..184]);

        // Second packet: 17 bytes payload, 167 bytes stuffing, PUSI=0, CC=3
        let p2 = &out[1].data;
        assert_eq!(p2[0], TS_SYNC_BYTE);
        assert_eq!(p2[1], 0x00);
        assert_eq!(p2[2], 0x42);
        assert_eq!(p2[3], 0x33);
        assert_eq!(p2[4], 166); // stuffing - 1 = 167 - 1
        assert_eq!(p2[5], 0x80); // discontinuity flag emitted
        assert!(p2[6..171].iter().all(|&b| b == 0xff));
        assert_eq!(&p2[171..188], &payload[184..]);
        assert!(!disc);
        assert_eq!(cc, 4);
    }

    #[test]
    fn pes_chain_and_invalid_pid_handling() {
        let mut state = TsPacketizerState::new(0x1FFF).unwrap();
        let mut out = Vec::new();
        let chain = vec![
            VlcFrame::new(vec![0xAA; 183]), // 1-byte adaptation field (stuffing = 1)
            VlcFrame::new(vec![0xBB; 10]),
        ];
        state.discontinuity = true;
        state.push_pes_chain(&chain, &mut |pkt| out.push(pkt)).unwrap();

        assert_eq!(out.len(), 2);
        // First packet: 183-byte payload => stuffing == 1 => adaptation_field_length == 0
        assert_eq!(out[0].data[1], 0x5F);
        assert_eq!(out[0].data[2], 0xFF);
        assert_eq!(out[0].data[3], 0x30);
        assert_eq!(out[0].data[4], 0x00);
        assert_eq!(&out[0].data[5..], &[0xAA; 183]);
        // Discontinuity could not fit in 1-byte adaptation field, so emitted on second packet.
        assert_eq!(out[1].data[1], 0x5F);
        assert_eq!(out[1].data[3], 0x31);
        assert_eq!(out[1].data[5], 0x80);
        assert!(!state.discontinuity);
        assert_eq!(state.continuity_counter, 2);

        let err = TsPacketizerState::new(0x2000).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
