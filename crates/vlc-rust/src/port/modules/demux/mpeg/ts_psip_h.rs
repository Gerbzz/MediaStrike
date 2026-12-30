//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psip.h`
//! (TS demux ATSC A/65 PSIP handling).
//!
//! Copyright (C) 2016 - VideoLAN Authors
//!
//! Upstream license provenance: GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), or GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//! as distributed with VideoLAN VLC.

#![allow(non_camel_case_types)]

use crate::prelude::*;
use std::collections::VecDeque;

/// Maximum EIT table depth minus one (`ATSC_EIT_MAX_DEPTH_MIN1`, keeps 4 * 3 hour tables).
pub const ATSC_EIT_MAX_DEPTH_MIN1: u16 = 3;

/// ATSC A/65 Master Guide Table (MGT) table_type values.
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

/// ATSC PSIP base PID and PSI table IDs.
pub const ATSC_BASE_PID: u16 = 0x1FFB;
pub const ATSC_MGT_TABLE_ID: u8 = 0xC7;
pub const ATSC_TVCT_TABLE_ID: u8 = 0xC8;
pub const ATSC_CVCT_TABLE_ID: u8 = 0xC9;
pub const ATSC_RRT_TABLE_ID: u8 = 0xCA;
pub const ATSC_EIT_TABLE_ID: u8 = 0xCB;
pub const ATSC_ETT_TABLE_ID: u8 = 0xCC;
pub const ATSC_STT_TABLE_ID: u8 = 0xCD;

/// ATSC A/65 PSIP descriptor tags.
pub const ATSC_DESCRIPTOR_CONTENT_ADVISORY: u8 = 0x87;
pub const ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME: u8 = 0xA0;

/// Standard MPEG-TS packet length in bytes and sync byte.
pub const TS_PACKET_SIZE: usize = 188;
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Classified ATSC A/65 MGT `table_type` field.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AtscTableType {
    TvctCurrent,
    TvctNext,
    CvctCurrent,
    CvctNext,
    ChannelEtt,
    Dccsct,
    Eit(u8),
    EventEtt(u8),
    Rrt(u8),
    Dcct(u8),
}

impl AtscTableType {
    /// Decodes a raw 16-bit MGT `table_type` identifier into a structured variant.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            ATSC_TABLE_TYPE_TVCT => Some(Self::TvctCurrent),
            ATSC_TABLE_TYPE_TVCT_NEXT => Some(Self::TvctNext),
            ATSC_TABLE_TYPE_CVCT => Some(Self::CvctCurrent),
            ATSC_TABLE_TYPE_CVCT_NEXT => Some(Self::CvctNext),
            ATSC_TABLE_TYPE_ETT => Some(Self::ChannelEtt),
            ATSC_TABLE_TYPE_DCCSCT => Some(Self::Dccsct),
            ATSC_TABLE_TYPE_EIT_0..=ATSC_TABLE_TYPE_EIT_127 => {
                Some(Self::Eit((raw - ATSC_TABLE_TYPE_EIT_0) as u8))
            }
            ATSC_TABLE_TYPE_ETT_0..=ATSC_TABLE_TYPE_ETT_127 => {
                Some(Self::EventEtt((raw - ATSC_TABLE_TYPE_ETT_0) as u8))
            }
            ATSC_TABLE_TYPE_RTT_1..=ATSC_TABLE_TYPE_RTT_255 => {
                Some(Self::Rrt((raw - 0x0300) as u8))
            }
            ATSC_TABLE_TYPE_DCCT_00..=ATSC_TABLE_TYPE_DCCT_FF => {
                Some(Self::Dcct((raw - ATSC_TABLE_TYPE_DCCT_00) as u8))
            }
            _ => None,
        }
    }

    /// Encodes this variant back to its 16-bit MGT `table_type` value.
    pub const fn to_raw(self) -> u16 {
        match self {
            Self::TvctCurrent => ATSC_TABLE_TYPE_TVCT,
            Self::TvctNext => ATSC_TABLE_TYPE_TVCT_NEXT,
            Self::CvctCurrent => ATSC_TABLE_TYPE_CVCT,
            Self::CvctNext => ATSC_TABLE_TYPE_CVCT_NEXT,
            Self::ChannelEtt => ATSC_TABLE_TYPE_ETT,
            Self::Dccsct => ATSC_TABLE_TYPE_DCCSCT,
            Self::Eit(idx) => ATSC_TABLE_TYPE_EIT_0 + (idx as u16 & 0x007F),
            Self::EventEtt(idx) => ATSC_TABLE_TYPE_ETT_0 + (idx as u16 & 0x007F),
            Self::Rrt(region) => 0x0300 + (region as u16),
            Self::Dcct(id) => ATSC_TABLE_TYPE_DCCT_00 + (id as u16),
        }
    }

    /// Returns `true` if this EIT or Event ETT index falls within `ATSC_EIT_MAX_DEPTH_MIN1`.
    pub const fn is_within_eit_depth(self) -> bool {
        match self {
            Self::Eit(idx) | Self::EventEtt(idx) => (idx as u16) <= ATSC_EIT_MAX_DEPTH_MIN1,
            _ => false,
        }
    }

    /// Maps an `Eit(k)` to its sibling `EventEtt(k)` (and vice versa).
    pub const fn sibling_xtt(self) -> Option<Self> {
        match self {
            Self::Eit(idx) => Some(Self::EventEtt(idx)),
            Self::EventEtt(idx) => Some(Self::Eit(idx)),
            _ => None,
        }
    }
}

/// Known ATSC PSIP PSI table IDs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AtscTableId {
    Mgt,
    Tvct,
    Cvct,
    Rrt,
    Eit,
    Ett,
    Stt,
}

impl AtscTableId {
    /// Converts a raw 8-bit PSI `table_id` byte into an `AtscTableId`.
    pub const fn from_u8(table_id: u8) -> Option<Self> {
        match table_id {
            ATSC_MGT_TABLE_ID => Some(Self::Mgt),
            ATSC_TVCT_TABLE_ID => Some(Self::Tvct),
            ATSC_CVCT_TABLE_ID => Some(Self::Cvct),
            ATSC_RRT_TABLE_ID => Some(Self::Rrt),
            ATSC_EIT_TABLE_ID => Some(Self::Eit),
            ATSC_ETT_TABLE_ID => Some(Self::Ett),
            ATSC_STT_TABLE_ID => Some(Self::Stt),
            _ => None,
        }
    }

    /// Returns the raw 8-bit PSI `table_id`.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Mgt => ATSC_MGT_TABLE_ID,
            Self::Tvct => ATSC_TVCT_TABLE_ID,
            Self::Cvct => ATSC_CVCT_TABLE_ID,
            Self::Rrt => ATSC_RRT_TABLE_ID,
            Self::Eit => ATSC_EIT_TABLE_ID,
            Self::Ett => ATSC_ETT_TABLE_ID,
            Self::Stt => ATSC_STT_TABLE_ID,
        }
    }
}

/// ATSC PSIP descriptor tags defined in `ts_psip.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AtscDescriptorTag {
    ContentAdvisory,
    ExtendedChannelName,
    Other(u8),
}

impl AtscDescriptorTag {
    /// Parses a descriptor tag byte.
    pub const fn from_u8(tag: u8) -> Self {
        match tag {
            ATSC_DESCRIPTOR_CONTENT_ADVISORY => Self::ContentAdvisory,
            ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME => Self::ExtendedChannelName,
            other => Self::Other(other),
        }
    }

    /// Converts back to the raw descriptor tag byte.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::ContentAdvisory => ATSC_DESCRIPTOR_CONTENT_ADVISORY,
            Self::ExtendedChannelName => ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME,
            Self::Other(tag) => tag,
        }
    }
}

/// Opaque ATSC PSIP demux context (`ts_psip_context_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsipContext {
    /// Demuxer instance identifier bound during `ts_psip_context_New`.
    pub demux_id: usize,
    /// Active MGT version (`-1` when no MGT has been received yet).
    pub version: i32,
    /// Assigned MGT `table_type` for EIT/ETT PID contexts (`0` for base PID).
    pub table_type: u16,
    /// Attached base PID callback target when `ATSC_Attach_Dvbpsi_Base_Decoders` succeeds.
    pub base_callback_pid: Option<u16>,
    /// Active PSI table IDs registered on this context's decoder handle.
    pub attached_table_ids: Vec<u8>,
    /// Number of TS packets pushed into this context.
    pub packets_pushed: u64,
    /// Bounded ring of raw 188-byte TS packets queued for PSI section reassembly.
    pub pending_packets: VecDeque<[u8; TS_PACKET_SIZE]>,
}

/// Upstream C type alias for `ts_psip_context_t`.
pub type ts_psip_context_t = TsPsipContext;

impl TsPsipContext {
    /// Allocates and initializes a new ATSC PSIP context bound to `demux_id`.
    pub fn new(demux_id: usize) -> Self {
        Self {
            demux_id,
            version: -1,
            table_type: 0,
            base_callback_pid: None,
            attached_table_ids: Vec::new(),
            packets_pushed: 0,
            pending_packets: VecDeque::new(),
        }
    }

    /// Returns `true` when at least one decoder is attached to this context.
    pub fn has_decoder(&self) -> bool {
        !self.attached_table_ids.is_empty()
    }

    /// Attaches the base STT decoder (`ATSC_STT_TABLE_ID`) for `cb_pid`.
    pub fn attach_base_decoders(&mut self, cb_pid: u16) -> bool {
        if cb_pid > 0x1FFF {
            return false;
        }
        self.base_callback_pid = Some(cb_pid);
        if !self.attached_table_ids.contains(&ATSC_STT_TABLE_ID) {
            self.attached_table_ids.push(ATSC_STT_TABLE_ID);
        }
        true
    }

    /// Detaches all active PSIP decoders and clears queued TS packets.
    pub fn detach_decoders(&mut self) {
        self.attached_table_ids.clear();
        self.base_callback_pid = None;
        self.pending_packets.clear();
    }

    /// Validates and pushes one 188-byte TS packet into the PSIP context.
    pub fn push_packet(&mut self, pkt_buffer: &[u8]) -> VlcResult<u16> {
        if pkt_buffer.len() < TS_PACKET_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "TS packet too short: expected at least {TS_PACKET_SIZE} bytes, got {}",
                pkt_buffer.len()
            )));
        }
        if pkt_buffer[0] != TS_SYNC_BYTE {
            return Err(VlcError::InvalidArg(format!(
                "invalid TS sync byte: expected 0x{TS_SYNC_BYTE:02X}, got 0x{:02X}",
                pkt_buffer[0]
            )));
        }
        let pkt_pid = (((pkt_buffer[1] as u16) & 0x1F) << 8) | (pkt_buffer[2] as u16);
        if self.has_decoder() {
            let mut packet = [0u8; TS_PACKET_SIZE];
            packet.copy_from_slice(&pkt_buffer[..TS_PACKET_SIZE]);
            if self.pending_packets.len() >= 64 {
                self.pending_packets.pop_front();
            }
            self.pending_packets.push_back(packet);
            self.packets_pushed = self.packets_pushed.saturating_add(1);
        }
        Ok(pkt_pid)
    }
}

/// Minimal PSIP PID descriptor mirroring `ts_pid_t` fields accessed by `ts_psip.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsipPid {
    /// 13-bit MPEG-TS Packet Identifier.
    pub pid: u16,
    /// `true` when the PID carries `TYPE_PSIP`.
    pub is_psip: bool,
    /// Owned PSIP context attached to this PID.
    pub ctx: Option<TsPsipContext>,
}

impl TsPsipPid {
    /// Creates a new PSIP-enabled PID entry with an attached `TsPsipContext`.
    pub fn new(pid: u16, is_psip: bool, ctx: Option<TsPsipContext>) -> Self {
        Self { pid, is_psip, ctx }
    }
}

/// Allocates a new `ts_psip_context_t` (`ts_psip_context_New`).
#[allow(non_snake_case)]
pub fn ts_psip_context_New(demux_id: usize) -> TsPsipContext {
    TsPsipContext::new(demux_id)
}

/// Releases a `ts_psip_context_t` (`ts_psip_context_Delete`).
#[allow(non_snake_case)]
pub fn ts_psip_context_Delete(mut ctx: TsPsipContext) {
    ctx.detach_decoders();
}

/// Pushes a 188-byte TS packet buffer into `pid`'s PSIP decoder (`ts_psip_Packet_Push`).
#[allow(non_snake_case)]
pub fn ts_psip_Packet_Push(pid: &mut TsPsipPid, pkt_buffer: &[u8]) -> VlcResult<()> {
    if !pid.is_psip {
        return Ok(());
    }
    let Some(ctx) = pid.ctx.as_mut() else {
        return Err(VlcError::NoObj);
    };
    if !ctx.has_decoder() {
        return Ok(());
    }
    let pkt_pid = ctx.push_packet(pkt_buffer)?;
    if pkt_pid != pid.pid {
        return Err(VlcError::InvalidArg(format!(
            "TS packet PID 0x{pkt_pid:04X} does not match PSIP PID 0x{:04X}",
            pid.pid
        )));
    }
    Ok(())
}

/// Attaches the base ATSC dvbpsi decoders (STT on `ATSC_BASE_PID`) (`ATSC_Attach_Dvbpsi_Base_Decoders`).
#[allow(non_snake_case)]
pub fn ATSC_Attach_Dvbpsi_Base_Decoders(ctx: &mut TsPsipContext, cb_pid: u16) -> bool {
    if cb_pid != ATSC_BASE_PID {
        ctx.detach_decoders();
        return false;
    }
    ctx.attach_base_decoders(cb_pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_packet(pid: u16, payload_byte: u8) -> [u8; TS_PACKET_SIZE] {
        let mut pkt = [payload_byte; TS_PACKET_SIZE];
        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = 0x40 | ((pid >> 8) as u8 & 0x1F);
        pkt[2] = (pid & 0xFF) as u8;
        pkt[3] = 0x10;
        pkt
    }

    #[test]
    fn constants_and_table_type_classification() {
        assert_eq!(ATSC_BASE_PID, 0x1FFB);
        assert_eq!(ATSC_MGT_TABLE_ID, 0xC7);
        assert_eq!(ATSC_STT_TABLE_ID, 0xCD);
        assert_eq!(ATSC_DESCRIPTOR_CONTENT_ADVISORY, 0x87);
        assert_eq!(ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME, 0xA0);

        let eit2 = AtscTableType::from_raw(ATSC_TABLE_TYPE_EIT_0 + 2).unwrap();
        assert_eq!(eit2, AtscTableType::Eit(2));
        assert!(eit2.is_within_eit_depth());
        assert_eq!(eit2.sibling_xtt(), Some(AtscTableType::EventEtt(2)));
        assert_eq!(eit2.to_raw(), 0x0102);

        let eit5 = AtscTableType::from_raw(ATSC_TABLE_TYPE_EIT_0 + 5).unwrap();
        assert!(!eit5.is_within_eit_depth());
        assert_eq!(AtscTableType::from_raw(0x9999), None);
    }

    #[test]
    fn table_id_and_descriptor_tag_roundtrip() {
        for raw in [
            ATSC_MGT_TABLE_ID,
            ATSC_TVCT_TABLE_ID,
            ATSC_CVCT_TABLE_ID,
            ATSC_RRT_TABLE_ID,
            ATSC_EIT_TABLE_ID,
            ATSC_ETT_TABLE_ID,
            ATSC_STT_TABLE_ID,
        ] {
            let parsed = AtscTableId::from_u8(raw).expect("valid ATSC table id");
            assert_eq!(parsed.as_u8(), raw);
        }
        assert_eq!(AtscTableId::from_u8(0x00), None);

        assert_eq!(
            AtscDescriptorTag::from_u8(ATSC_DESCRIPTOR_CONTENT_ADVISORY),
            AtscDescriptorTag::ContentAdvisory
        );
        assert_eq!(
            AtscDescriptorTag::from_u8(ATSC_DESCRIPTOR_EXTENDED_CHANNEL_NAME),
            AtscDescriptorTag::ExtendedChannelName
        );
        assert_eq!(AtscDescriptorTag::from_u8(0x81).as_u8(), 0x81);
    }

    #[test]
    fn context_lifecycle_attach_and_packet_push() {
        let mut ctx = ts_psip_context_New(42);
        assert_eq!(ctx.demux_id, 42);
        assert_eq!(ctx.version, -1);
        assert!(!ctx.has_decoder());

        assert!(!ATSC_Attach_Dvbpsi_Base_Decoders(&mut ctx, 0x0010));
        assert!(ATSC_Attach_Dvbpsi_Base_Decoders(&mut ctx, ATSC_BASE_PID));
        assert!(ctx.has_decoder());
        assert_eq!(ctx.attached_table_ids, vec![ATSC_STT_TABLE_ID]);

        let mut pid = TsPsipPid::new(ATSC_BASE_PID, true, Some(ctx));
        let pkt = make_ts_packet(ATSC_BASE_PID, 0xAA);
        ts_psip_Packet_Push(&mut pid, &pkt).expect("valid base PID packet");
        assert_eq!(pid.ctx.as_ref().unwrap().packets_pushed, 1);

        let wrong_pid_pkt = make_ts_packet(0x0100, 0xBB);
        assert!(matches!(
            ts_psip_Packet_Push(&mut pid, &wrong_pid_pkt),
            Err(VlcError::InvalidArg(_))
        ));

        let ctx_owned = pid.ctx.take().unwrap();
        ts_psip_context_Delete(ctx_owned);
    }

    #[test]
    fn packet_push_ignores_non_psip_and_rejects_malformed_sync_or_length() {
        let ctx = ts_psip_context_New(1);
        let mut non_psip = TsPsipPid::new(ATSC_BASE_PID, false, Some(ctx));
        ts_psip_Packet_Push(&mut non_psip, &[0u8; 10]).expect("non-PSIP PID is a no-op");

        let mut active_ctx = ts_psip_context_New(2);
        assert!(ATSC_Attach_Dvbpsi_Base_Decoders(&mut active_ctx, ATSC_BASE_PID));
        let mut psip = TsPsipPid::new(ATSC_BASE_PID, true, Some(active_ctx));

        assert!(matches!(
            ts_psip_Packet_Push(&mut psip, &[TS_SYNC_BYTE; 100]),
            Err(VlcError::InvalidArg(_))
        ));
        let mut bad_sync = make_ts_packet(ATSC_BASE_PID, 0x00);
        bad_sync[0] = 0x00;
        assert!(matches!(
            ts_psip_Packet_Push(&mut psip, &bad_sync),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
