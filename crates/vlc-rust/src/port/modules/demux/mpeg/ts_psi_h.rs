//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_psi.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts_psi.h` (Transport Stream input module for VLC)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`, preserving all constants, enums, types, and public
//! contracts from `modules/demux/mpeg/ts_psi.h` (together with the forward-
//! declared `ts_pid_t` / `ts_pmt_t` / `demux_t` interface contracts required
//! by its declarations).

use std::fmt;

use crate::prelude::*;

/// Program Association Table (PAT) PID (`TS_PSI_PAT_PID`).
pub const TS_PSI_PAT_PID: u16 = 0x0000;

/// Special program number assigned when user PMT omits an explicit program number
/// (`TS_USER_PMT_NUMBER`).
pub const TS_USER_PMT_NUMBER: u16 = 0;

/// Standard MPEG-TS packet length in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG-TS packet sync byte (`0x47`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Minimum valid user-assignable PID (PIDs 0 and 1 are reserved for PAT/CAT).
pub const TS_MIN_USER_PID: u16 = 2;

/// Exclusive upper bound on 13-bit MPEG-TS PIDs (`2^13 = 8192`).
pub const TS_MAX_PID_EXCLUSIVE: u16 = 8192;

/// PMT registration descriptor classification (`ts_pmt_registration_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPmtRegistrationType {
    /// No special broadcast registration descriptor detected (`TS_PMT_REGISTRATION_NONE`).
    #[default]
    None = 0,
    /// Blu-ray Disc (`HDMV`) registration (`TS_PMT_REGISTRATION_BLURAY`).
    Bluray = 1,
    /// ATSC (`GA94`) registration (`TS_PMT_REGISTRATION_ATSC`).
    Atsc = 2,
    /// ARIB registration (`TS_PMT_REGISTRATION_ARIB`).
    Arib = 3,
}

/// C-constant alias for [`TsPmtRegistrationType::None`].
pub const TS_PMT_REGISTRATION_NONE: TsPmtRegistrationType = TsPmtRegistrationType::None;
/// C-constant alias for [`TsPmtRegistrationType::Bluray`].
pub const TS_PMT_REGISTRATION_BLURAY: TsPmtRegistrationType = TsPmtRegistrationType::Bluray;
/// C-constant alias for [`TsPmtRegistrationType::Atsc`].
pub const TS_PMT_REGISTRATION_ATSC: TsPmtRegistrationType = TsPmtRegistrationType::Atsc;
/// C-constant alias for [`TsPmtRegistrationType::Arib`].
pub const TS_PMT_REGISTRATION_ARIB: TsPmtRegistrationType = TsPmtRegistrationType::Arib;

impl TsPmtRegistrationType {
    /// Converts a raw C integer discriminant into a [`TsPmtRegistrationType`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::Bluray),
            2 => Some(Self::Atsc),
            3 => Some(Self::Arib),
            _ => None,
        }
    }

    /// Returns the canonical name for this registration type.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Bluray => "bluray",
            Self::Atsc => "atsc",
            Self::Arib => "arib",
        }
    }
}

impl fmt::Display for TsPmtRegistrationType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// PSI table kind attached to a [`TsPsiContext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TsPsiTableKind {
    /// Program Association Table (`PAT`, PID `0x0000`).
    Pat,
    /// Program Map Table (`PMT`).
    Pmt,
}

/// PID classification subset relevant to PSI demuxing (`ts_pid_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPsiPidKind {
    /// Unassigned PID (`TYPE_FREE`).
    #[default]
    Free,
    /// PAT PID (`TYPE_PAT`).
    Pat,
    /// PMT PID (`TYPE_PMT`).
    Pmt,
    /// Elementary stream PID (`TYPE_STREAM`).
    Stream,
    /// Other SI/CAT/PSIP PID.
    Other,
}

/// Lightweight PID view mirroring the fields of `ts_pid_t` used by `ts_psi.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPsiPid {
    /// 13-bit packet identifier (`0..8192`).
    pub pid: u16,
    /// PID role (`TYPE_PAT`, `TYPE_PMT`, etc.).
    pub kind: TsPsiPidKind,
    /// Optional expected continuity counter (`0..15`) for PSI packet pushes.
    pub last_cc: Option<u8>,
    /// Whether at least one valid packet has been seen on this PID (`FLAG_SEEN`).
    pub seen: bool,
}

impl TsPsiPid {
    /// Creates a new [`TsPsiPid`] descriptor.
    pub const fn new(pid: u16, kind: TsPsiPidKind) -> Self {
        Self {
            pid,
            kind,
            last_cc: None,
            seen: false,
        }
    }
}

/// EN 50221 CA PMT list management action (`ca_pmt_list_management`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CaPmtListManagement {
    More = 0x00,
    First = 0x01,
    Last = 0x02,
    #[default]
    Only = 0x03,
    Add = 0x04,
    Update = 0x05,
}

/// EN 50221 CA PMT command identifier (`ca_pmt_cmd_id`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CaPmtCmdId {
    #[default]
    OkDescrambling = 0x01,
    OkMmi = 0x02,
    Query = 0x03,
    NotSelected = 0x04,
}

/// Elementary stream entry inside [`CaPmtInfo`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CaPmtStream {
    pub stream_type: u8,
    pub elementary_pid: u16,
    pub ca_descriptors: Vec<Vec<u8>>,
}

/// EN 50221 Conditional Access PMT payload (`en50221_capmt_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CaPmtInfo {
    pub list_management: CaPmtListManagement,
    pub cmd_id: CaPmtCmdId,
    pub program_number: u16,
    pub version_number: u8,
    pub program_descriptors: Vec<Vec<u8>>,
    pub streams: Vec<CaPmtStream>,
}

/// PMT metadata snapshot passed to [`send_capmt_update`] (`ts_pmt_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsPmtDescriptor {
    /// Program number (`i_number`).
    pub program_number: u16,
    /// Current PMT version (`0..=31`).
    pub version_number: u8,
    /// Detected registration type (`ts_pmt_registration_type_t`).
    pub registration_type: TsPmtRegistrationType,
    /// Program-level CA descriptors (tag `0x09` raw bodies).
    pub ca_descriptors: Vec<Vec<u8>>,
    /// Elementary streams belonging to this program.
    pub streams: Vec<CaPmtStream>,
}

/// PSI decoder context (`ts_psi_context_t`).
///
/// Manages table attachment state, incremental PSI section reassembly across
/// 188-byte TS packets, and optional EN 50221 CA PMT state.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPsiContext {
    /// Opaque demux identifier / user cookie associated with the context.
    pub demux_id: u64,
    /// Currently attached PSI table kind, if any (`pf_detach != NULL` in C).
    pub attached_table: Option<TsPsiTableKind>,
    /// Callback user data tag recorded by [`ts_psi_pat_attach`].
    pub callback_tag: Option<u64>,
    /// Optional CA PMT snapshot (`p_capmt`).
    pub capmt: Option<CaPmtInfo>,
    /// Partial PSI section assembly buffer.
    section_buf: Vec<u8>,
    /// Expected total section length (`3 + section_length`), when known.
    expected_len: Option<usize>,
    /// Total TS packets pushed through [`ts_psi_packet_push`].
    pub packets_pushed: u64,
    /// Total complete PSI sections emitted.
    pub sections_completed: u64,
    /// Last updated timestamp (`VlcTick`) for diagnostics.
    pub last_update_tick: VlcTick,
}

impl TsPsiContext {
    /// Allocates and initializes a new [`TsPsiContext`] (`ts_psi_context_New`).
    pub fn new(demux_id: u64) -> Self {
        Self {
            demux_id,
            attached_table: None,
            callback_tag: None,
            capmt: None,
            section_buf: Vec::new(),
            expected_len: None,
            packets_pushed: 0,
            sections_completed: 0,
            last_update_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns `true` if a PAT or PMT decoder callback is currently attached.
    pub const fn is_attached(&self) -> bool {
        self.attached_table.is_some()
    }

    /// Detaches any active table decoder and releases CA PMT state (`ts_psi_context_Delete`).
    pub fn detach_and_clear(&mut self) {
        self.attached_table = None;
        self.callback_tag = None;
        self.capmt = None;
        self.section_buf.clear();
        self.expected_len = None;
    }

    /// Pushes PSI payload bytes into the section reassembler and returns any
    /// newly completed raw PSI section (`table_id .. CRC_32`).
    fn push_psi_payload(&mut self, payload: &[u8], pusi: bool) -> Option<Vec<u8>> {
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
            // Note: If a previous section was in progress and pointer > 0, append tail;
            // otherwise reset cleanly at the new section start.
            let mut completed = None;
            if pointer > 0 && !self.section_buf.is_empty() {
                self.section_buf.extend_from_slice(&rest[..pointer]);
                completed = self.try_take_complete_section();
            }
            self.section_buf.clear();
            self.expected_len = None;

            let new_start = &rest[pointer..];
            if !new_start.is_empty() && new_start[0] != 0xFF {
                self.section_buf.extend_from_slice(new_start);
                if let Some(sec) = self.try_take_complete_section() {
                    completed = Some(sec);
                }
            }
            return completed;
        }

        if self.section_buf.is_empty() {
            return None;
        }
        self.section_buf.extend_from_slice(payload);
        self.try_take_complete_section()
    }

    fn try_take_complete_section(&mut self) -> Option<Vec<u8>> {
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
        Some(section)
    }
}

impl Drop for TsPsiContext {
    fn drop(&mut self) {
        self.detach_and_clear();
    }
}

/// Pure-Rust equivalent of `ts_psi_context_New(demux_t *)`.
pub fn ts_psi_context_new(demux_id: u64) -> TsPsiContext {
    TsPsiContext::new(demux_id)
}

/// Pure-Rust equivalent of `ts_psi_context_Delete(ts_psi_context_t *)`.
pub fn ts_psi_context_delete(mut ctx: TsPsiContext) {
    ctx.detach_and_clear();
}

/// Attaches the PAT decoder to a PAT PID (`ts_psi_PAT_Attach`).
///
/// Mirrors the upstream guard: returns `false` unless `pid.kind == TsPsiPidKind::Pat`
/// and `pid.pid == TS_PSI_PAT_PID`.
pub fn ts_psi_pat_attach(pid: &TsPsiPid, ctx: &mut TsPsiContext, callback_tag: u64) -> bool {
    if pid.kind != TsPsiPidKind::Pat || pid.pid != TS_PSI_PAT_PID {
        return false;
    }
    ctx.attached_table = Some(TsPsiTableKind::Pat);
    ctx.callback_tag = Some(callback_tag);
    true
}

/// Pushes a 188-byte MPEG-TS packet into the PSI context (`ts_psi_Packet_Push`).
///
/// Validates the TS sync byte (`0x47`), PID match, adaptation field offset,
/// and continuity counter, and reassembles PSI sections when `TsPsiPidKind::Pat`
/// or `TsPsiPidKind::Pmt` is active.
pub fn ts_psi_packet_push(
    pid: &mut TsPsiPid,
    ctx: &mut TsPsiContext,
    pkt_buffer: &[u8],
) -> VlcResult<Option<Vec<u8>>> {
    if pid.kind != TsPsiPidKind::Pat && pid.kind != TsPsiPidKind::Pmt {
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
    if let Some(prev_cc) = pid.last_cc {
        if (afc & 0x01) != 0 && ((prev_cc + 1) & 0x0F) != cc {
            // Discontinuity resets partial section assembly.
            ctx.section_buf.clear();
            ctx.expected_len = None;
        }
    }
    pid.last_cc = Some(cc);
    ctx.packets_pushed += 1;

    // Adaptation field control: 0b01 = payload only, 0b11 = adaptation + payload.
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
    Ok(ctx.push_psi_payload(payload, pusi))
}

/// Codec/stream specification parsed for a user-defined ES entry in [`user_pmt`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum UserPmtCodecSpec {
    /// Explicit category + 4CC (`video=h264`, `audio=mp4a`, `spu=subt`, etc.).
    Fourcc {
        category: EsCategory,
        fourcc: VlcFourcc,
    },
    /// Numeric MPEG-TS stream_type (`0x1b`, `27`, `0x0f`, etc.).
    StreamType(i32),
}

/// Elementary stream entry parsed by [`user_pmt`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UserPmtEsSpec {
    /// Elementary stream PID (`2..8192`).
    pub pid: u16,
    /// Codec or stream type specification.
    pub spec: UserPmtCodecSpec,
}

/// Parsed user PMT specification matching `UserPmt(demux_t *, const char *)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UserPmtSpec {
    /// PMT PID (`2..8192`).
    pub pmt_pid: u16,
    /// Program number (`TS_USER_PMT_NUMBER` when omitted or `0`).
    pub program_number: u16,
    /// PCR PID (`Some` when explicitly set via `:pcr` or defaulted to first ES PID).
    pub pcr_pid: Option<u16>,
    /// Elementary streams declared in the specification string.
    pub streams: Vec<UserPmtEsSpec>,
}

/// Parses a C-style base-0 integer prefix (`0x..` hex, `0..` octal, or decimal)
/// and returns `(value, remaining_slice)`, mirroring `strtoul(..., 0)`.
fn parse_c_base0_u32(input: &str) -> Option<(u32, &str)> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }

    let (radix, digits_src) = if let Some(rest) = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")) {
        (16, rest)
    } else if trimmed.starts_with('0')
        && trimmed.as_bytes().get(1).is_some_and(|b| matches!(b, b'0'..=b'7'))
    {
        (8, &trimmed[1..])
    } else {
        (10, trimmed)
    };

    let end = digits_src
        .char_indices()
        .take_while(|&(_, c)| c.is_digit(radix))
        .map(|(idx, c)| idx + c.len_utf8())
        .last()
        .unwrap_or(0);

    if end == 0 {
        if radix == 10 && trimmed.starts_with('0') {
            return Some((0, &trimmed[1..]));
        }
        return None;
    }

    let val = u32::from_str_radix(&digits_src[..end], radix).ok()?;
    Some((val, &digits_src[end..]))
}

fn validate_user_pid(raw: u32) -> VlcResult<u16> {
    if raw < TS_MIN_USER_PID as u32 || raw >= TS_MAX_PID_EXCLUSIVE as u32 {
        return Err(VlcError::InvalidArg(format!(
            "PID {raw} out of valid range ({TS_MIN_USER_PID}..{TS_MAX_PID_EXCLUSIVE})"
        )));
    }
    Ok(raw as u16)
}

/// Parses a VLC `--ts-user-pmt` format string (`UserPmt(demux_t *, const char *)`).
///
/// Format: `<pmt_pid>[:<program_number>][=<es_pid>:<pcr|stream_type|cat=4cc>,...]`
///
/// Examples:
/// - `"100:1=101:video=h264,102:audio=mp4a,101:pcr"`
/// - `"0x42=0x44:0x1b,0x45:0x0f"`
pub fn user_pmt(fmt: &str) -> VlcResult<UserPmtSpec> {
    let (raw_pmt_pid, mut rest) = parse_c_base0_u32(fmt)
        .ok_or_else(|| VlcError::InvalidArg("missing PMT PID in UserPmt format".to_string()))?;
    let pmt_pid = validate_user_pid(raw_pmt_pid)?;

    let mut program_number = TS_USER_PMT_NUMBER;
    if let Some(after_colon) = rest.strip_prefix(':') {
        let (prog, after_prog) = parse_c_base0_u32(after_colon)
            .ok_or_else(|| VlcError::InvalidArg("invalid program number in UserPmt".to_string()))?;
        program_number = u16::try_from(prog)
            .map_err(|_| VlcError::InvalidArg(format!("program number out of range: {prog}")))?;
        rest = after_prog;
    }

    let mut pcr_pid: Option<u16> = None;
    let mut streams: Vec<UserPmtEsSpec> = Vec::new();

    if let Some((_, es_list)) = rest.split_once('=') {
        for entry in es_list.split(',') {
            if entry.is_empty() {
                continue;
            }
            let Some((raw_es_pid, es_rest)) = parse_c_base0_u32(entry) else {
                continue;
            };
            let Some(es_opt) = es_rest.strip_prefix(':') else {
                continue;
            };
            let Ok(es_pid) = validate_user_pid(raw_es_pid) else {
                continue;
            };

            if es_opt == "pcr" {
                pcr_pid = Some(es_pid);
                continue;
            }

            if pcr_pid.is_none() {
                pcr_pid = Some(es_pid);
            }

            let spec = if let Some((kind_str, fourcc_str)) = es_opt.split_once('=') {
                if fourcc_str.len() == 4 {
                    let b = fourcc_str.as_bytes();
                    let fourcc = VlcFourcc::from_bytes([b[0], b[1], b[2], b[3]]);
                    let category = match kind_str {
                        "video" => EsCategory::Video,
                        "audio" => EsCategory::Audio,
                        "spu" => EsCategory::Spu,
                        _ => EsCategory::Unknown,
                    };
                    UserPmtCodecSpec::Fourcc { category, fourcc }
                } else {
                    let (st, trailing) = parse_c_base0_u32(es_opt).unwrap_or((0, ""));
                    if !trailing.is_empty() && st == 0 {
                        UserPmtCodecSpec::StreamType(0)
                    } else {
                        UserPmtCodecSpec::StreamType(st as i32)
                    }
                }
            } else {
                let (st, trailing) = parse_c_base0_u32(es_opt).unwrap_or((0, ""));
                if !trailing.is_empty() && st == 0 {
                    UserPmtCodecSpec::StreamType(0)
                } else {
                    UserPmtCodecSpec::StreamType(st as i32)
                }
            };

            streams.push(UserPmtEsSpec { pid: es_pid, spec });
        }
    }

    Ok(UserPmtSpec {
        pmt_pid,
        program_number,
        pcr_pid,
        streams,
    })
}

/// Builds or updates an EN 50221 CA PMT payload for a PMT descriptor
/// (`SendCAPMTUpdate(demux_t *, const ts_pmt_t *)`).
///
/// Selects `CaPmtListManagement::Update` when a prior CA PMT exists for the
/// same program, or `CaPmtListManagement::Only` for an initial/single program.
pub fn send_capmt_update(
    pmt: &TsPmtDescriptor,
    capmt_slot: &mut Option<CaPmtInfo>,
) -> VlcResult<CaPmtInfo> {
    if pmt.program_number == TS_USER_PMT_NUMBER && pmt.streams.is_empty() {
        return Err(VlcError::InvalidArg(
            "cannot build CA PMT update for empty user program 0".to_string(),
        ));
    }

    let list_management = match capmt_slot {
        Some(prev) if prev.program_number == pmt.program_number => CaPmtListManagement::Update,
        _ => CaPmtListManagement::Only,
    };

    let info = CaPmtInfo {
        list_management,
        cmd_id: CaPmtCmdId::OkDescrambling,
        program_number: pmt.program_number,
        version_number: pmt.version_number & 0x1F,
        program_descriptors: pmt.ca_descriptors.clone(),
        streams: pmt.streams.clone(),
    };
    *capmt_slot = Some(info.clone());
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_type_roundtrip_and_constants() {
        assert_eq!(TS_PMT_REGISTRATION_NONE as i32, 0);
        assert_eq!(TS_PMT_REGISTRATION_BLURAY as i32, 1);
        assert_eq!(TS_PMT_REGISTRATION_ATSC as i32, 2);
        assert_eq!(TS_PMT_REGISTRATION_ARIB as i32, 3);

        for raw in 0..=3 {
            let parsed = TsPmtRegistrationType::from_i32(raw).expect("valid discriminant");
            assert_eq!(parsed as i32, raw);
            assert!(!parsed.to_string().is_empty());
        }
        assert_eq!(TsPmtRegistrationType::from_i32(4), None);
    }

    #[test]
    fn context_lifecycle_attach_and_packet_push() {
        let mut ctx = ts_psi_context_new(42);
        assert!(!ctx.is_attached());

        let non_pat = TsPsiPid::new(0x0100, TsPsiPidKind::Pmt);
        assert!(!ts_psi_pat_attach(&non_pat, &mut ctx, 7));

        let mut pat = TsPsiPid::new(TS_PSI_PAT_PID, TsPsiPidKind::Pat);
        assert!(ts_psi_pat_attach(&pat, &mut ctx, 99));
        assert!(ctx.is_attached());
        assert_eq!(ctx.attached_table, Some(TsPsiTableKind::Pat));
        assert_eq!(ctx.callback_tag, Some(99));

        // Build a minimal valid 188-byte TS packet carrying a 12-byte PAT section.
        let mut pkt = [0xFFu8; TS_PACKET_SIZE];
        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = 0x40; // PUSI = 1, PID high = 0
        pkt[2] = 0x00; // PID low = 0 (PAT)
        pkt[3] = 0x10; // payload only, CC = 0
        pkt[4] = 0x00; // pointer_field = 0
        pkt[5] = 0x00; // table_id = 0x00 (PAT)
        pkt[6] = 0xB0; // section_syntax_indicator=1, section_length high=0
        pkt[7] = 0x09; // section_length = 9 -> total section = 12 bytes
        pkt[8..17].copy_from_slice(&[0x00, 0x01, 0xC1, 0x00, 0x00, 0x00, 0x01, 0xE1, 0x00]);

        let sec = ts_psi_packet_push(&mut pat, &mut ctx, &pkt)
            .expect("valid TS packet")
            .expect("complete PAT section");
        assert_eq!(sec.len(), 12);
        assert_eq!(sec[0], 0x00);
        assert!(pat.seen);
        assert_eq!(ctx.packets_pushed, 1);
        assert_eq!(ctx.sections_completed, 1);

        ts_psi_context_delete(ctx);
    }

    #[test]
    fn user_pmt_parses_decimal_hex_and_fourcc_specs() {
        let spec = user_pmt("100:1=101:video=h264,102:audio=mp4a,103:pcr").unwrap();
        assert_eq!(spec.pmt_pid, 100);
        assert_eq!(spec.program_number, 1);
        assert_eq!(spec.pcr_pid, Some(103));
        assert_eq!(spec.streams.len(), 2);
        assert_eq!(
            spec.streams[0],
            UserPmtEsSpec {
                pid: 101,
                spec: UserPmtCodecSpec::Fourcc {
                    category: EsCategory::Video,
                    fourcc: VlcFourcc::from_bytes(*b"h264"),
                }
            }
        );
        assert_eq!(
            spec.streams[1],
            UserPmtEsSpec {
                pid: 102,
                spec: UserPmtCodecSpec::Fourcc {
                    category: EsCategory::Audio,
                    fourcc: VlcFourcc::from_bytes(*b"mp4a"),
                }
            }
        );

        let hex_spec = user_pmt("0x42=0x44:0x1b").unwrap();
        assert_eq!(hex_spec.pmt_pid, 0x42);
        assert_eq!(hex_spec.program_number, TS_USER_PMT_NUMBER);
        assert_eq!(hex_spec.pcr_pid, Some(0x44));
        assert_eq!(
            hex_spec.streams[0].spec,
            UserPmtCodecSpec::StreamType(0x1b)
        );

        assert!(user_pmt("1:1=100:0x1b").is_err());
        assert!(user_pmt("8192").is_err());
    }

    #[test]
    fn send_capmt_update_tracks_initial_and_subsequent_updates() {
        let pmt = TsPmtDescriptor {
            program_number: 10,
            version_number: 3,
            registration_type: TsPmtRegistrationType::Atsc,
            ca_descriptors: vec![vec![0x09, 0x04, 0x0B, 0x00, 0xE1, 0x23]],
            streams: vec![CaPmtStream {
                stream_type: 0x1B,
                elementary_pid: 0x0101,
                ca_descriptors: Vec::new(),
            }],
        };

        let mut slot = None;
        let first = send_capmt_update(&pmt, &mut slot).unwrap();
        assert_eq!(first.list_management, CaPmtListManagement::Only);
        assert_eq!(first.program_number, 10);
        assert_eq!(first.version_number, 3);

        let second = send_capmt_update(&pmt, &mut slot).unwrap();
        assert_eq!(second.list_management, CaPmtListManagement::Update);
    }
}
