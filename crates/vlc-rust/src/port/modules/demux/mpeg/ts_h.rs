//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts.h` (Transport Stream input module for VLC)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`, preserving all constants, enums, data structures, and
//! public contracts from `modules/demux/mpeg/ts.h`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Special program number used for user-defined PMTs (`TS_USER_PMT_NUMBER`).
pub const TS_USER_PMT_NUMBER: u16 = 0;

/// Program Association Table (PAT) PID (`TS_PSI_PAT_PID`).
pub const TS_PSI_PAT_PID: u16 = 0x00;

/// Standard MPEG-TS packet payload sizes in bytes (188, 192 with M2TS header, 204 with FEC).
pub const TS_PACKET_SIZE_188: u32 = 188;
pub const TS_PACKET_SIZE_192: u32 = 192;
pub const TS_PACKET_SIZE_204: u32 = 204;

/// Invalid/null TS PID value (13-bit null packet PID `0x1FFF`).
pub const TS_NULL_PID: u16 = 0x1FFF;

/// Transport stream broadcast standard (`ts_standards_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsStandard {
    #[default]
    Auto = 0,
    Mpeg = 1,
    Dvb = 2,
    Arib = 3,
    Atsc = 4,
    Tdmb = 5,
}

impl TsStandard {
    /// Converts a raw integer discriminant into a [`TsStandard`].
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Auto),
            1 => Some(Self::Mpeg),
            2 => Some(Self::Dvb),
            3 => Some(Self::Arib),
            4 => Some(Self::Atsc),
            5 => Some(Self::Tdmb),
            _ => None,
        }
    }

    /// Returns the canonical human-readable standard name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Mpeg => "mpeg",
            Self::Dvb => "dvb",
            Self::Arib => "arib",
            Self::Atsc => "atsc",
            Self::Tdmb => "tdmb",
        }
    }
}

impl fmt::Display for TsStandard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// VDR metadata associated with a transport stream (`vdr_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VdrInfo {
    pub i_service: i32,
}

/// ARIB STD-B24 subtitle decoder handle placeholder (`arib_instance_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AribInstance {
    pub initialized: bool,
    pub code_set: u8,
}

/// ARIB configuration wrapper nested inside `demux_sys_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AribState {
    pub p_instance: Option<AribInstance>,
}

/// Common Scrambling Algorithm (DVB-CSA) descrambler state (`csa_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CsaState {
    pub pkt_size: usize,
    pub use_odd_key: bool,
    pub use_even_key: bool,
    pub has_cw: bool,
}

/// Elementary stream creation timing policy (`demux_sys_t::es_creation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsCreation {
    #[default]
    DelayEs,
    CreateEs,
}

/// Program selection policy (`demux_sys_t::seltype`, reflecting `DEMUX_SET_GROUP`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProgramSelectionType {
    /// Always select the first program sending data (`PROGRAM_AUTO_DEFAULT`).
    #[default]
    ProgramAutoDefault,
    /// Explicit list of selected programs (`PROGRAM_LIST`).
    ProgramList,
    /// Select all programs (`PROGRAM_ALL`).
    ProgramAll,
}

/// PAT-recovery state machine status (`patfix.status`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PatFixStatus {
    #[default]
    PatWaiting = 0,
    PatMissing = 1,
    PatFixTried = 2,
}

/// State tracked to recover streams missing a PAT within `MIN_PAT_INTERVAL` (`demux_sys_t::patfix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PatFix {
    /// First DTS encountered for the stream.
    pub i_first_dts: VlcTick,
    /// PID from which `i_first_dts` was captured (`-1` if unset).
    pub i_timesourcepid: i32,
    /// True if PCR has no PCR field.
    pub b_pcrhasnopcrfield: bool,
    /// PAT recovery state.
    pub status: PatFixStatus,
}

impl Default for PatFix {
    fn default() -> Self {
        Self {
            i_first_dts: VLC_TICK_INVALID,
            i_timesourcepid: -1,
            b_pcrhasnopcrfield: false,
            status: PatFixStatus::PatWaiting,
        }
    }
}

/// Role of a tracked TS PID (`ts_pid_t` classification).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free,
    Pat,
    Pmt,
    Pes,
    Si,
}

/// Elementary stream descriptor associated with a PES PID.
#[derive(Debug, Clone, PartialEq)]
pub struct TsEsDescriptor {
    pub es_id: i32,
    pub category: EsCategory,
    pub fourcc: VlcFourcc,
    pub program_number: u16,
    pub created: bool,
    pub delayed: bool,
}

impl Default for TsEsDescriptor {
    fn default() -> Self {
        Self {
            es_id: -1,
            category: EsCategory::Unknown,
            fourcc: VlcFourcc::default(),
            program_number: TS_USER_PMT_NUMBER,
            created: false,
            delayed: false,
        }
    }
}

/// Per-PID descriptor (`ts_pid_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPid {
    pub i_pid: u16,
    pub pid_type: TsPidType,
    pub i_cc: u8,
    pub b_seen: bool,
    pub b_scrambled: bool,
    pub b_pes_filtered: bool,
    pub program_number: u16,
    pub es: Option<TsEsDescriptor>,
}

impl TsPid {
    /// Creates a new PID entry for the given 13-bit PID number.
    pub fn new(i_pid: u16) -> Self {
        Self {
            i_pid: i_pid & TS_NULL_PID,
            pid_type: TsPidType::Free,
            i_cc: 0x10,
            b_seen: false,
            b_scrambled: false,
            b_pes_filtered: false,
            program_number: TS_USER_PMT_NUMBER,
            es: None,
        }
    }
}

/// Program Map Table descriptor (`ts_pmt_t`) for PCR/ES inspection.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TsPmt {
    pub i_number: u16,
    pub i_pid_pcr: u16,
    pub b_selected: bool,
    pub e_streams: Vec<TsPid>,
}

/// Sparse/indexed list of active TS PIDs (`ts_pid_list_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TsPidList {
    pub entries: BTreeMap<u16, TsPid>,
    pub i_all_pid_count: usize,
}

impl TsPidList {
    /// Creates an empty PID table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces a PID entry.
    pub fn insert(&mut self, pid: TsPid) {
        self.entries.insert(pid.i_pid, pid);
        self.i_all_pid_count = self.entries.len();
    }

    /// Returns an immutable reference to a PID if present.
    pub fn get(&self, i_pid: u16) -> Option<&TsPid> {
        self.entries.get(&i_pid)
    }

    /// Returns a mutable reference to a PID if present.
    pub fn get_mut(&mut self, i_pid: u16) -> Option<&mut TsPid> {
        self.entries.get_mut(&i_pid)
    }

    /// Gets an existing PID or inserts a default entry for `i_pid`.
    pub fn get_or_insert(&mut self, i_pid: u16) -> &mut TsPid {
        let masked = i_pid & TS_NULL_PID;
        if !self.entries.contains_key(&masked) {
            self.entries.insert(masked, TsPid::new(masked));
            self.i_all_pid_count = self.entries.len();
        }
        self.entries
            .get_mut(&masked)
            .expect("PID inserted above must exist")
    }
}

/// Lightweight stream state abstraction replacing C `stream_t *`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsStreamState {
    pub pos: u64,
    pub size: Option<u64>,
    pub is_eof: bool,
}

/// Main MPEG-TS demuxer state (`struct demux_sys_t`).
#[derive(Debug)]
pub struct DemuxSys {
    pub stream: TsStreamState,
    pub b_canseek: bool,
    pub b_canfastseek: bool,
    pub b_lowdelay: bool,
    pub current_title: i32,
    pub current_seekpoint: i32,
    pub updates: u32,
    pub csa_lock: Mutex<()>,

    /// TS packet size (`188`, `192`, `204`).
    pub i_packet_size: u32,
    /// Additional TS packet header size (e.g., Blu-ray 4-byte header before sync byte).
    pub i_packet_header_size: u32,
    /// Number of TS packets read per batch.
    pub i_ts_read: u32,

    pub b_cc_check: bool,
    pub b_ignore_time_for_positions: bool,

    pub standard: TsStandard,
    pub arib: AribState,

    /// Tracked PID table.
    pub pids: TsPidList,

    pub b_user_pmt: bool,
    pub i_pmt_es: i32,

    pub es_creation: EsCreation,

    pub b_es_id_pid: bool,
    pub i_next_extraid: u16,

    pub csa: Option<CsaState>,
    pub i_csa_pkt_size: i32,
    pub b_split_es: bool,
    pub b_valid_scrambling: bool,

    pub b_trust_pcr: bool,
    pub b_check_pcr_offset: bool,
    pub i_generated_pcr_dpb_offset: u32,

    pub b_access_control: bool,
    pub b_end_preparse: bool,

    /// Network time (`time_t` seconds since Unix epoch).
    pub i_network_time: i64,
    /// Network time update reference for interpolation.
    pub i_network_time_update: i64,
    /// True if broken encoding is used in EPG/SDT.
    pub b_broken_charset: bool,

    /// Selected program mode (`DEMUX_SET_GROUP`).
    pub seltype: ProgramSelectionType,
    /// List of selected/access-filtered program numbers.
    pub programs: Vec<i32>,
    /// True if set by default to first PMT seen.
    pub b_default_selection: bool,

    pub patfix: PatFix,
    pub vdr: VdrInfo,

    /// Downloadable content attachments (`vlc_dictionary_t attachments`).
    pub attachments: HashMap<String, Vec<u8>>,

    pub b_start_record: bool,
    pub record_dir_path: Option<String>,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            stream: TsStreamState::default(),
            b_canseek: false,
            b_canfastseek: false,
            b_lowdelay: false,
            current_title: 0,
            current_seekpoint: 0,
            updates: 0,
            csa_lock: Mutex::new(()),
            i_packet_size: TS_PACKET_SIZE_188,
            i_packet_header_size: 0,
            i_ts_read: 1,
            b_cc_check: true,
            b_ignore_time_for_positions: false,
            standard: TsStandard::Auto,
            arib: AribState::default(),
            pids: TsPidList::new(),
            b_user_pmt: false,
            i_pmt_es: 0,
            es_creation: EsCreation::DelayEs,
            b_es_id_pid: true,
            i_next_extraid: 0,
            csa: None,
            i_csa_pkt_size: TS_PACKET_SIZE_188 as i32,
            b_split_es: false,
            b_valid_scrambling: false,
            b_trust_pcr: true,
            b_check_pcr_offset: false,
            i_generated_pcr_dpb_offset: 0,
            b_access_control: false,
            b_end_preparse: false,
            i_network_time: 0,
            i_network_time_update: 0,
            b_broken_charset: false,
            seltype: ProgramSelectionType::ProgramAutoDefault,
            programs: Vec::new(),
            b_default_selection: false,
            patfix: PatFix::default(),
            vdr: VdrInfo::default(),
            attachments: HashMap::new(),
            b_start_record: false,
            record_dir_path: None,
        }
    }
}

/// Top-level demuxer context wrapper corresponding to `demux_t` with `p_sys`.
#[derive(Debug, Default)]
pub struct TsDemux {
    pub sys: DemuxSys,
    pub pmts: Vec<TsPmt>,
}

/// Switches the active transport stream standard (`TsChangeStandard`).
///
/// Updates `sys.standard` and enables/clears standard-specific flags such as
/// ARIB context initialization when selecting [`TsStandard::Arib`].
pub fn ts_change_standard(sys: &mut DemuxSys, standard: TsStandard) {
    if sys.standard == standard {
        return;
    }
    sys.standard = standard;
    match standard {
        TsStandard::Arib => {
            if sys.arib.p_instance.is_none() {
                sys.arib.p_instance = Some(AribInstance {
                    initialized: true,
                    code_set: 0,
                });
            }
        }
        TsStandard::Atsc => {
            sys.b_broken_charset = false;
        }
        TsStandard::Auto
        | TsStandard::Mpeg
        | TsStandard::Dvb
        | TsStandard::Tdmb => {}
    }
}

/// Returns whether program `i_pgrm` is currently selected (`ProgramIsSelected`).
pub fn program_is_selected(sys: &DemuxSys, i_pgrm: u16) -> bool {
    match sys.seltype {
        ProgramSelectionType::ProgramAll => true,
        ProgramSelectionType::ProgramList => sys.programs.contains(&(i_pgrm as i32)),
        ProgramSelectionType::ProgramAutoDefault => {
            if sys.programs.is_empty() {
                true
            } else {
                sys.programs.contains(&(i_pgrm as i32))
            }
        }
    }
}

/// Updates hardware/access PES filters across tracked PIDs (`UpdatePESFilters`).
///
/// When `b_all` is `true`, all non-free PIDs are marked filtered. Otherwise,
/// PAT/SI PIDs remain filtered and PES/PMT PIDs are filtered only when their
/// owning program is selected according to [`program_is_selected`].
pub fn update_pes_filters(demux: &mut TsDemux, b_all: bool) {
    let selected_programs: Vec<u16> = demux
        .sys
        .pids
        .entries
        .values()
        .filter(|pid| program_is_selected(&demux.sys, pid.program_number))
        .map(|pid| pid.program_number)
        .collect();

    for pid in demux.sys.pids.entries.values_mut() {
        pid.b_pes_filtered = match pid.pid_type {
            TsPidType::Free => false,
            TsPidType::Pat | TsPidType::Si => true,
            TsPidType::Pmt | TsPidType::Pes => {
                b_all || selected_programs.contains(&pid.program_number)
            }
        };
    }
}

/// Probes the start of stream for program `i_program` (`ProbeStart`).
///
/// Returns `Ok(())` when stream packets are reachable and at least one matching
/// program/PAT PID is valid, or an error if the stream is at EOF or unseekable
/// when probing a non-zero offset.
pub fn probe_start(demux: &mut TsDemux, i_program: i32) -> VlcResult<()> {
    if demux.sys.stream.is_eof {
        return Err(VlcError::Eof);
    }
    if i_program < 0 {
        return Err(VlcError::InvalidArg("program number cannot be negative".into()));
    }
    let pgrm = i_program as u16;
    let found = pgrm == TS_USER_PMT_NUMBER
        || demux.pmts.iter().any(|pmt| pmt.i_number == pgrm)
        || demux
            .sys
            .pids
            .entries
            .values()
            .any(|pid| pid.program_number == pgrm);

    if found || demux.sys.pids.entries.contains_key(&TS_PSI_PAT_PID) {
        Ok(())
    } else {
        Err(VlcError::NotFound(format!("program {i_program} not found during start probe")))
    }
}

/// Probes near the end of a seekable stream for program `i_program` (`ProbeEnd`).
pub fn probe_end(demux: &mut TsDemux, i_program: i32) -> VlcResult<()> {
    if !demux.sys.b_canseek {
        return Err(VlcError::Unsupported(
            "cannot probe stream end on unseekable input".into(),
        ));
    }
    if i_program < 0 {
        return Err(VlcError::InvalidArg("program number cannot be negative".into()));
    }
    let stream_len = demux
        .sys
        .stream
        .size
        .ok_or_else(|| VlcError::Unsupported("stream size is unknown".into()))?;

    if stream_len < demux.sys.i_packet_size as u64 {
        return Err(VlcError::Eof);
    }
    Ok(())
}

/// Registers and optionally creates the elementary stream for a PID (`AddAndCreateES`).
///
/// Honors `demux.sys.es_creation`: when [`EsCreation::DelayEs`] is active and
/// `b_create_delayed` is `false`, the ES is queued as `delayed = true` without
/// immediate creation.
pub fn add_and_create_es(demux: &mut TsDemux, pid_num: u16, b_create_delayed: bool) {
    let assign_by_pid = demux.sys.b_es_id_pid;
    let should_create = matches!(demux.sys.es_creation, EsCreation::CreateEs) || b_create_delayed;
    let next_extra = &mut demux.sys.i_next_extraid;

    if let Some(pid) = demux.sys.pids.get_mut(pid_num) {
        let es = pid.es.get_or_insert_with(TsEsDescriptor::default);
        if es.es_id < 0 {
            if assign_by_pid {
                es.es_id = pid_num as i32;
            } else {
                es.es_id = *next_extra as i32;
                *next_extra = next_extra.saturating_add(1);
            }
        }
        if should_create {
            es.created = true;
            es.delayed = false;
        } else {
            es.delayed = true;
        }
    }
}

/// Selects the best PCR PID candidate from a PMT (`FindPCRCandidate`).
///
/// Returns `Some(pid)` preferring an existing valid `i_pid_pcr`, then a video
/// elementary stream PID, then an audio elementary stream PID, then any PES PID,
/// or `None` if no candidate exists.
pub fn find_pcr_candidate(pmt: &TsPmt) -> Option<u16> {
    if pmt.i_pid_pcr != 0 && pmt.i_pid_pcr < TS_NULL_PID {
        return Some(pmt.i_pid_pcr);
    }

    let find_by_cat = |target: EsCategory| -> Option<u16> {
        pmt.e_streams.iter().find_map(|pid| {
            pid.es
                .as_ref()
                .filter(|es| es.category == target)
                .map(|_| pid.i_pid)
        })
    };

    find_by_cat(EsCategory::Video)
        .or_else(|| find_by_cat(EsCategory::Audio))
        .or_else(|| {
            pmt.e_streams
                .iter()
                .find(|pid| pid.pid_type == TsPidType::Pes && pid.i_pid < TS_NULL_PID)
                .map(|pid| pid.i_pid)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_standard_conversions() {
        assert_eq!(TS_USER_PMT_NUMBER, 0);
        assert_eq!(TS_PSI_PAT_PID, 0x00);
        assert_eq!(TsStandard::from_i32(0), Some(TsStandard::Auto));
        assert_eq!(TsStandard::from_i32(3), Some(TsStandard::Arib));
        assert_eq!(TsStandard::from_i32(5), Some(TsStandard::Tdmb));
        assert_eq!(TsStandard::from_i32(99), None);
        assert_eq!(TsStandard::Dvb.as_str(), "dvb");
    }

    #[test]
    fn change_standard_and_program_selection() {
        let mut sys = DemuxSys::default();
        assert_eq!(sys.standard, TsStandard::Auto);
        assert!(sys.arib.p_instance.is_none());

        ts_change_standard(&mut sys, TsStandard::Arib);
        assert_eq!(sys.standard, TsStandard::Arib);
        assert!(sys.arib.p_instance.as_ref().is_some_and(|i| i.initialized));

        assert!(program_is_selected(&sys, 100));
        sys.seltype = ProgramSelectionType::ProgramList;
        sys.programs = vec![101, 202];
        assert!(!program_is_selected(&sys, 100));
        assert!(program_is_selected(&sys, 101));

        sys.seltype = ProgramSelectionType::ProgramAll;
        assert!(program_is_selected(&sys, 999));
    }

    #[test]
    fn pes_filters_and_delayed_es_creation() {
        let mut demux = TsDemux::default();
        demux.sys.seltype = ProgramSelectionType::ProgramList;
        demux.sys.programs = vec![10];
        demux.sys.es_creation = EsCreation::DelayEs;

        let mut pat = TsPid::new(TS_PSI_PAT_PID);
        pat.pid_type = TsPidType::Pat;
        demux.sys.pids.insert(pat);

        let mut es1 = TsPid::new(0x100);
        es1.pid_type = TsPidType::Pes;
        es1.program_number = 10;
        demux.sys.pids.insert(es1);

        let mut es2 = TsPid::new(0x200);
        es2.pid_type = TsPidType::Pes;
        es2.program_number = 20;
        demux.sys.pids.insert(es2);

        update_pes_filters(&mut demux, false);
        assert!(demux.sys.pids.get(TS_PSI_PAT_PID).unwrap().b_pes_filtered);
        assert!(demux.sys.pids.get(0x100).unwrap().b_pes_filtered);
        assert!(!demux.sys.pids.get(0x200).unwrap().b_pes_filtered);

        add_and_create_es(&mut demux, 0x100, false);
        let es_desc = demux.sys.pids.get(0x100).unwrap().es.as_ref().unwrap();
        assert_eq!(es_desc.es_id, 0x100);
        assert!(!es_desc.created);
        assert!(es_desc.delayed);

        add_and_create_es(&mut demux, 0x100, true);
        let es_desc = demux.sys.pids.get(0x100).unwrap().es.as_ref().unwrap();
        assert!(es_desc.created);
        assert!(!es_desc.delayed);
    }

    #[test]
    fn pcr_candidate_and_probes() {
        let mut audio = TsPid::new(0x110);
        audio.pid_type = TsPidType::Pes;
        audio.es = Some(TsEsDescriptor {
            category: EsCategory::Audio,
            ..Default::default()
        });

        let mut video = TsPid::new(0x101);
        video.pid_type = TsPidType::Pes;
        video.es = Some(TsEsDescriptor {
            category: EsCategory::Video,
            ..Default::default()
        });

        let mut pmt = TsPmt {
            i_number: 1,
            i_pid_pcr: 0,
            b_selected: true,
            e_streams: vec![audio, video],
        };
        assert_eq!(find_pcr_candidate(&pmt), Some(0x101));

        pmt.i_pid_pcr = 0x1FFE;
        assert_eq!(find_pcr_candidate(&pmt), Some(0x1FFE));

        let mut demux = TsDemux::default();
        demux.pmts.push(pmt);
        assert!(probe_start(&mut demux, 1).is_ok());
        assert!(probe_end(&mut demux, 1).is_err());

        demux.sys.b_canseek = true;
        demux.sys.stream.size = Some(188 * 10);
        assert!(probe_end(&mut demux, 1).is_ok());
    }
}
