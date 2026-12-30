//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_si.h`
//! (`ts_psi_eit.h : TS demuxer SI handling`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts_si.h` (Transport Stream input module for VLC)
//! - Copyright (C) 2014-2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`, preserving all constants, running-status definitions,
//! types, and public function contracts from `modules/demux/mpeg/ts_si.h`
//! (along with the forward-declared `ts_pid_t` / `demux_t` interface boundary).

use std::fmt;

use crate::prelude::*;

/// Service Description Table / Bouquet Association Table PID (`TS_SI_SDT_PID`).
pub const TS_SI_SDT_PID: u16 = 0x11;

/// Event Information Table PID (`TS_SI_EIT_PID`).
pub const TS_SI_EIT_PID: u16 = 0x12;

/// Time and Date Table / Time Offset Table PID (`TS_SI_TDT_PID`).
pub const TS_SI_TDT_PID: u16 = 0x14;

/// Time and Date Table identifier (`TS_SI_TDT_TABLE_ID`).
pub const TS_SI_TDT_TABLE_ID: u8 = 0x70;

/// Time Offset Table identifier (`TS_SI_TOT_TABLE_ID`).
pub const TS_SI_TOT_TABLE_ID: u8 = 0x73;

/// DVB running status: undefined (`TS_SI_RUNSTATUS_UNDEFINED`).
pub const TS_SI_RUNSTATUS_UNDEFINED: u8 = 0x00;

/// DVB running status: not running / stopped (`TS_SI_RUNSTATUS_STOPPED`).
pub const TS_SI_RUNSTATUS_STOPPED: u8 = 0x01;

/// DVB running status: starts in a few seconds (`TS_SI_RUNSTATUS_STARTING`).
pub const TS_SI_RUNSTATUS_STARTING: u8 = 0x02;

/// DVB running status: pausing (`TS_SI_RUNSTATUS_PAUSING`).
pub const TS_SI_RUNSTATUS_PAUSING: u8 = 0x03;

/// DVB running status: running (`TS_SI_RUNSTATUS_RUNNING`).
pub const TS_SI_RUNSTATUS_RUNNING: u8 = 0x04;

/// DVB running status: service off-air (`TS_SI_RUNSTATUS_OFF_AIR`).
pub const TS_SI_RUNSTATUS_OFF_AIR: u8 = 0x05;

/// Standard MPEG-TS packet length in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG-TS packet sync byte (`0x47`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// DVB Service Information running status (`TS_SI_RUNSTATUS_*`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsSiRunStatus {
    /// Undefined (`TS_SI_RUNSTATUS_UNDEFINED`, `0x00`).
    #[default]
    Undefined = TS_SI_RUNSTATUS_UNDEFINED,
    /// Not running / stopped (`TS_SI_RUNSTATUS_STOPPED`, `0x01`).
    Stopped = TS_SI_RUNSTATUS_STOPPED,
    /// Starts in a few seconds (`TS_SI_RUNSTATUS_STARTING`, `0x02`).
    Starting = TS_SI_RUNSTATUS_STARTING,
    /// Pausing (`TS_SI_RUNSTATUS_PAUSING`, `0x03`).
    Pausing = TS_SI_RUNSTATUS_PAUSING,
    /// Running (`TS_SI_RUNSTATUS_RUNNING`, `0x04`).
    Running = TS_SI_RUNSTATUS_RUNNING,
    /// Service off-air (`TS_SI_RUNSTATUS_OFF_AIR`, `0x05`).
    OffAir = TS_SI_RUNSTATUS_OFF_AIR,
}

impl TsSiRunStatus {
    /// Converts a raw 3-bit DVB running status field (`0x00..=0x05`) to [`TsSiRunStatus`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            TS_SI_RUNSTATUS_UNDEFINED => Some(Self::Undefined),
            TS_SI_RUNSTATUS_STOPPED => Some(Self::Stopped),
            TS_SI_RUNSTATUS_STARTING => Some(Self::Starting),
            TS_SI_RUNSTATUS_PAUSING => Some(Self::Pausing),
            TS_SI_RUNSTATUS_RUNNING => Some(Self::Running),
            TS_SI_RUNSTATUS_OFF_AIR => Some(Self::OffAir),
            _ => None,
        }
    }

    /// Returns the raw DVB running status byte value.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns a canonical human-readable label for this running status.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Undefined => "undefined",
            Self::Stopped => "stopped",
            Self::Starting => "starting",
            Self::Pausing => "pausing",
            Self::Running => "running",
            Self::OffAir => "off_air",
        }
    }
}

impl fmt::Display for TsSiRunStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// DVB SI table classification routed by an attached SI decoder.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TsSiTableKind {
    /// Service Description Table (PID `0x11`, `table_id == 0x42`).
    Sdt,
    /// Event Information Table (PID `0x12`, `table_id == 0x4E` or `0x50..=0x5F`).
    Eit,
    /// Time and Date Table (PID `0x14`, `table_id == 0x70`).
    Tdt,
    /// Time Offset Table (PID `0x14`, `table_id == 0x73`).
    Tot,
    /// Any other SI sub-table identifier.
    Other(u8),
}

impl TsSiTableKind {
    /// Classifies an SI sub-table from its PID and `table_id` according to DVB SI rules.
    pub const fn classify(pid: u16, table_id: u8) -> Option<Self> {
        match pid {
            TS_SI_SDT_PID if table_id == 0x42 => Some(Self::Sdt),
            TS_SI_EIT_PID if table_id == 0x4E || (table_id >= 0x50 && table_id <= 0x5F) => {
                Some(Self::Eit)
            }
            TS_SI_TDT_PID if table_id == TS_SI_TDT_TABLE_ID => Some(Self::Tdt),
            TS_SI_TDT_PID if table_id == TS_SI_TOT_TABLE_ID => Some(Self::Tot),
            TS_SI_SDT_PID | TS_SI_EIT_PID | TS_SI_TDT_PID => Some(Self::Other(table_id)),
            _ => None,
        }
    }
}

/// PID classification subset relevant to SI demuxing (`ts_pid_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsSiPidKind {
    /// Unassigned PID (`TYPE_FREE`).
    #[default]
    Free,
    /// Service Information PID (`TYPE_SI`).
    Si,
    /// Non-SI PID (PAT/PMT/PES/etc.).
    Other,
}

/// SI decoder context (`struct ts_si_context_t`).
///
/// Tracks the owning demux handle, active table version (`i_version`),
/// decoder attachment state, and incremental SI section reassembly across
/// 188-byte MPEG-TS packets.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsSiContext {
    /// Opaque demux identifier associated with this context (`demux_t *`).
    pub demux_id: u64,
    /// Last seen SI table version (`i_version`, initialized to `-1`).
    pub version: i32,
    /// Whether a demux/table decoder is currently attached (`dvbpsi_decoder_present`).
    pub decoder_present: bool,
    /// Registered `(table_id, extension, kind)` sub-tables discovered on this PID.
    pub attached_tables: Vec<(u8, u16, TsSiTableKind)>,
    /// Partial SI section assembly buffer.
    section_buf: Vec<u8>,
    /// Expected total section length (`3 + section_length`), when header bytes are available.
    expected_len: Option<usize>,
    /// Total TS packets pushed through [`ts_si_packet_push`].
    pub packets_pushed: u64,
    /// Total complete SI sections reassembled.
    pub sections_completed: u64,
    /// Timestamp (`VlcTick`) of the most recent completed section or update.
    pub last_update_tick: VlcTick,
}

impl TsSiContext {
    /// Allocates and initializes a new [`TsSiContext`] (`ts_si_context_New`).
    pub fn new(demux_id: u64) -> Self {
        Self {
            demux_id,
            version: -1,
            decoder_present: false,
            attached_tables: Vec::new(),
            section_buf: Vec::new(),
            expected_len: None,
            packets_pushed: 0,
            sections_completed: 0,
            last_update_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns `true` if the SI table demux decoder is currently attached.
    pub const fn is_decoder_present(&self) -> bool {
        self.decoder_present
    }

    /// Detaches any active SI table decoders and clears buffered partial sections
    /// (`ts_si_context_Delete`).
    pub fn detach_and_clear(&mut self) {
        self.decoder_present = false;
        self.attached_tables.clear();
        self.section_buf.clear();
        self.expected_len = None;
    }

    fn push_si_payload(&mut self, pid: u16, payload: &[u8], pusi: bool) -> Option<Vec<u8>> {
        if pusi {
            if payload.is_empty() {
                return None;
            }
            let pointer = payload[0] as usize;
            let rest = &payload[1..];
            if pointer > rest.len() {
                self.section_buf.clear();
                self.expected_len = None;
                return None;
            }

            let mut completed = None;
            if pointer > 0 && !self.section_buf.is_empty() {
                self.section_buf.extend_from_slice(&rest[..pointer]);
                completed = self.try_take_complete_section(pid);
            }
            self.section_buf.clear();
            self.expected_len = None;

            let new_start = &rest[pointer..];
            if !new_start.is_empty() && new_start[0] != 0xFF {
                self.section_buf.extend_from_slice(new_start);
                if let Some(sec) = self.try_take_complete_section(pid) {
                    completed = Some(sec);
                }
            }
            return completed;
        }

        if self.section_buf.is_empty() {
            return None;
        }
        self.section_buf.extend_from_slice(payload);
        self.try_take_complete_section(pid)
    }

    fn try_take_complete_section(&mut self, pid: u16) -> Option<Vec<u8>> {
        if self.expected_len.is_none() && self.section_buf.len() >= 3 {
            let section_length =
                (((self.section_buf[1] & 0x0F) as usize) << 8) | (self.section_buf[2] as usize);
            self.expected_len = Some(3 + section_length);
        }
        let total = self.expected_len?;
        if self.section_buf.len() < total {
            return None;
        }

        let section = self.section_buf[..total].to_vec();
        self.section_buf.clear();
        self.expected_len = None;
        self.sections_completed += 1;

        if section.len() >= 6 && (section[1] & 0x80) != 0 {
            let table_id = section[0];
            let extension = u16::from_be_bytes([section[3], section[4]]);
            self.version = ((section[5] >> 1) & 0x1F) as i32;
            if let Some(kind) = TsSiTableKind::classify(pid, table_id) {
                if !self
                    .attached_tables
                    .iter()
                    .any(|&(tid, ext, _)| tid == table_id && ext == extension)
                {
                    self.attached_tables.push((table_id, extension, kind));
                }
            }
        } else if let Some(&table_id) = section.first() {
            if let Some(kind) = TsSiTableKind::classify(pid, table_id) {
                if !self
                    .attached_tables
                    .iter()
                    .any(|&(tid, ext, _)| tid == table_id && ext == 0)
                {
                    self.attached_tables.push((table_id, 0, kind));
                }
            }
        }

        Some(section)
    }
}

impl Drop for TsSiContext {
    fn drop(&mut self) {
        self.detach_and_clear();
    }
}

/// C-compatible type alias for `typedef struct ts_si_context_t ts_si_context_t;`.
#[allow(non_camel_case_types)]
pub type ts_si_context_t = TsSiContext;

/// Lightweight PID view mirroring the fields of `ts_pid_t` used by `ts_si.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsSiPid {
    /// 13-bit packet identifier (`0..8192`).
    pub pid: u16,
    /// PID role (`TYPE_SI`, etc.).
    pub kind: TsSiPidKind,
    /// Optional continuity counter (`0..15`) from the previous TS packet.
    pub last_cc: Option<u8>,
    /// Whether at least one valid packet has been seen on this PID.
    pub seen: bool,
    /// Attached SI decoder context (`p_pid->u.p_si->p_ctx`).
    pub context: Option<TsSiContext>,
}

impl TsSiPid {
    /// Creates a new [`TsSiPid`] descriptor without an attached [`TsSiContext`].
    pub const fn new(pid: u16, kind: TsSiPidKind) -> Self {
        Self {
            pid,
            kind,
            last_cc: None,
            seen: false,
            context: None,
        }
    }

    /// Creates a new [`TsSiPid`] descriptor owning `context`.
    pub fn with_context(pid: u16, kind: TsSiPidKind, context: TsSiContext) -> Self {
        Self {
            pid,
            kind,
            last_cc: None,
            seen: false,
            context: Some(context),
        }
    }

    /// Associates a [`TsSiContext`] with this PID.
    pub fn set_context(&mut self, context: TsSiContext) {
        self.context = Some(context);
    }
}

/// C-compatible forward-declaration alias for `ts_pid_t` in `ts_si.h`.
#[allow(non_camel_case_types)]
pub type ts_pid_t = TsSiPid;

/// Allocates a new SI decoder context (`ts_si_context_New(demux_t *)`).
pub fn ts_si_context_new(demux_id: u64) -> TsSiContext {
    TsSiContext::new(demux_id)
}

/// Detaches and releases an SI decoder context (`ts_si_context_Delete(ts_si_context_t *)`).
pub fn ts_si_context_delete(mut ctx: TsSiContext) {
    ctx.detach_and_clear();
}

/// Attaches the SI tables demux decoder to an SI PID (`ts_attach_SI_Tables_Decoders(ts_pid_t *)`).
///
/// Mirrors the upstream contract:
/// - Returns `false` unless `pid.kind == TsSiPidKind::Si` and `pid.context` is present.
/// - Returns `true` immediately if a decoder is already attached.
/// - Otherwise marks `decoder_present = true` so incoming SI sections on `pid` are decoded.
pub fn ts_attach_si_tables_decoders(pid: &mut TsSiPid) -> bool {
    if pid.kind != TsSiPidKind::Si {
        return false;
    }
    let Some(ctx) = pid.context.as_mut() else {
        return false;
    };
    if ctx.decoder_present {
        return true;
    }
    ctx.decoder_present = true;
    true
}

/// Pushes a 188-byte MPEG-TS packet into an SI PID's decoder context (`ts_si_Packet_Push`).
///
/// Validates the TS sync byte (`0x47`), PID match, adaptation field offset,
/// and continuity counter. When `pid.kind == TsSiPidKind::Si` and the SI decoder
/// is attached, reassembles and returns any completed raw SI section.
pub fn ts_si_packet_push(pid: &mut TsSiPid, pkt_buffer: &[u8]) -> VlcResult<Option<Vec<u8>>> {
    if pid.kind != TsSiPidKind::Si {
        return Ok(None);
    }
    if pkt_buffer.len() < TS_PACKET_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "TS packet shorter than {TS_PACKET_SIZE} bytes: {}",
            pkt_buffer.len()
        )));
    }
    if pkt_buffer[0] != TS_SYNC_BYTE {
        return Err(VlcError::InvalidArg(format!(
            "invalid TS sync byte: 0x{:02x}",
            pkt_buffer[0]
        )));
    }

    let pkt_pid = (((pkt_buffer[1] & 0x1F) as u16) << 8) | (pkt_buffer[2] as u16);
    if pkt_pid != pid.pid {
        return Err(VlcError::InvalidArg(format!(
            "packet PID {pkt_pid} does not match target PID {}",
            pid.pid
        )));
    }

    let pusi = (pkt_buffer[1] & 0x40) != 0;
    let afc = (pkt_buffer[3] >> 4) & 0x03;
    let cc = pkt_buffer[3] & 0x0F;

    pid.seen = true;

    let Some(ctx) = pid.context.as_mut() else {
        pid.last_cc = Some(cc);
        return Ok(None);
    };
    if !ctx.decoder_present {
        pid.last_cc = Some(cc);
        return Ok(None);
    }

    if let Some(prev_cc) = pid.last_cc {
        if (afc & 0x01) != 0 && ((prev_cc + 1) & 0x0F) != cc {
            ctx.section_buf.clear();
            ctx.expected_len = None;
        }
    }
    pid.last_cc = Some(cc);
    ctx.packets_pushed += 1;

    let payload_offset = match afc {
        0b01 => 4,
        0b11 => {
            let af_len = pkt_buffer[4] as usize;
            let offset = 5 + af_len;
            if offset > TS_PACKET_SIZE {
                return Err(VlcError::InvalidArg(format!(
                    "adaptation field length {af_len} exceeds TS packet bounds"
                )));
            }
            offset
        }
        _ => return Ok(None),
    };

    let payload = &pkt_buffer[payload_offset..TS_PACKET_SIZE];
    Ok(ctx.push_si_payload(pid.pid, payload, pusi))
}

/// C-name wrapper for [`ts_si_context_new`].
#[allow(non_snake_case)]
pub fn ts_si_context_New(demux_id: u64) -> ts_si_context_t {
    ts_si_context_new(demux_id)
}

/// C-name wrapper for [`ts_si_context_delete`].
#[allow(non_snake_case)]
pub fn ts_si_context_Delete(ctx: ts_si_context_t) {
    ts_si_context_delete(ctx);
}

/// C-name wrapper for [`ts_attach_si_tables_decoders`].
#[allow(non_snake_case)]
pub fn ts_attach_SI_Tables_Decoders(pid: &mut ts_pid_t) -> bool {
    ts_attach_si_tables_decoders(pid)
}

/// C-name wrapper for [`ts_si_packet_push`].
#[allow(non_snake_case)]
pub fn ts_si_Packet_Push(pid: &mut ts_pid_t, pkt_buffer: &[u8]) -> VlcResult<Option<Vec<u8>>> {
    ts_si_packet_push(pid, pkt_buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn si_constants_and_run_status_roundtrip() {
        assert_eq!(TS_SI_SDT_PID, 0x11);
        assert_eq!(TS_SI_EIT_PID, 0x12);
        assert_eq!(TS_SI_TDT_PID, 0x14);
        assert_eq!(TS_SI_TDT_TABLE_ID, 0x70);
        assert_eq!(TS_SI_TOT_TABLE_ID, 0x73);

        let raw_values = [
            TS_SI_RUNSTATUS_UNDEFINED,
            TS_SI_RUNSTATUS_STOPPED,
            TS_SI_RUNSTATUS_STARTING,
            TS_SI_RUNSTATUS_PAUSING,
            TS_SI_RUNSTATUS_RUNNING,
            TS_SI_RUNSTATUS_OFF_AIR,
        ];
        for (idx, &raw) in raw_values.iter().enumerate() {
            assert_eq!(raw as usize, idx);
            let status = TsSiRunStatus::from_u8(raw).expect("valid DVB running status");
            assert_eq!(status.as_u8(), raw);
            assert!(!status.to_string().is_empty());
        }
        assert_eq!(TsSiRunStatus::from_u8(0x06), None);
    }

    #[test]
    fn context_lifecycle_and_table_classification() {
        let ctx = ts_si_context_New(77);
        assert_eq!(ctx.demux_id, 77);
        assert_eq!(ctx.version, -1);
        assert!(!ctx.is_decoder_present());
        ts_si_context_Delete(ctx);

        assert_eq!(
            TsSiTableKind::classify(TS_SI_SDT_PID, 0x42),
            Some(TsSiTableKind::Sdt)
        );
        assert_eq!(
            TsSiTableKind::classify(TS_SI_EIT_PID, 0x4E),
            Some(TsSiTableKind::Eit)
        );
        assert_eq!(
            TsSiTableKind::classify(TS_SI_EIT_PID, 0x55),
            Some(TsSiTableKind::Eit)
        );
        assert_eq!(
            TsSiTableKind::classify(TS_SI_TDT_PID, TS_SI_TDT_TABLE_ID),
            Some(TsSiTableKind::Tdt)
        );
        assert_eq!(
            TsSiTableKind::classify(TS_SI_TDT_PID, TS_SI_TOT_TABLE_ID),
            Some(TsSiTableKind::Tot)
        );
        assert_eq!(TsSiTableKind::classify(0x0000, 0x00), None);
    }

    #[test]
    fn attach_si_tables_decoders_guards_and_idempotency() {
        let mut free_pid = TsSiPid::with_context(
            TS_SI_EIT_PID,
            TsSiPidKind::Free,
            ts_si_context_new(1),
        );
        assert!(!ts_attach_SI_Tables_Decoders(&mut free_pid));

        let mut no_ctx_pid = TsSiPid::new(TS_SI_EIT_PID, TsSiPidKind::Si);
        assert!(!ts_attach_SI_Tables_Decoders(&mut no_ctx_pid));

        let mut si_pid = TsSiPid::with_context(
            TS_SI_EIT_PID,
            TsSiPidKind::Si,
            ts_si_context_new(1),
        );
        assert!(ts_attach_SI_Tables_Decoders(&mut si_pid));
        assert!(si_pid.context.as_ref().unwrap().is_decoder_present());
        // Calling attach a second time returns true idempotently.
        assert!(ts_attach_SI_Tables_Decoders(&mut si_pid));
    }

    #[test]
    fn packet_push_reassembles_tdt_and_rejects_invalid_packets() {
        let mut tdt_pid = TsSiPid::with_context(
            TS_SI_TDT_PID,
            TsSiPidKind::Si,
            ts_si_context_new(10),
        );
        assert!(ts_attach_si_tables_decoders(&mut tdt_pid));

        // TDT has section_syntax_indicator=0 and fixed 5-byte UTC_time payload (total 8 bytes).
        let mut pkt = [0xFFu8; TS_PACKET_SIZE];
        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = 0x40; // PUSI = 1, PID high = 0x00
        pkt[2] = TS_SI_TDT_PID as u8;
        pkt[3] = 0x10; // payload only, CC = 0
        pkt[4] = 0x00; // pointer_field = 0
        pkt[5] = TS_SI_TDT_TABLE_ID; // table_id = 0x70
        pkt[6] = 0x70; // section_syntax_indicator = 0, section_length high = 0
        pkt[7] = 0x05; // section_length = 5 -> total section = 8 bytes
        pkt[8..13].copy_from_slice(&[0xDA, 0xC1, 0x12, 0x34, 0x56]);

        let sec = ts_si_Packet_Push(&mut tdt_pid, &pkt)
            .expect("valid TDT TS packet")
            .expect("complete TDT section");
        assert_eq!(sec.len(), 8);
        assert_eq!(sec[0], TS_SI_TDT_TABLE_ID);
        assert!(tdt_pid.seen);

        let ctx = tdt_pid.context.as_ref().unwrap();
        assert_eq!(ctx.packets_pushed, 1);
        assert_eq!(ctx.sections_completed, 1);
        assert_eq!(
            ctx.attached_tables,
            vec![(TS_SI_TDT_TABLE_ID, 0, TsSiTableKind::Tdt)]
        );

        // Wrong sync byte must return InvalidArg.
        let mut bad_pkt = pkt;
        bad_pkt[0] = 0x00;
        assert!(matches!(
            ts_si_packet_push(&mut tdt_pid, &bad_pkt),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
