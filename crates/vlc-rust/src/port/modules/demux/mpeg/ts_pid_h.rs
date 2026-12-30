//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_pid.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_pid.h` (Transport Stream input module for VLC)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`, faithfully porting every constant, flag, enum, struct,
//! iterator, hardware-filter contract, and PID lifecycle state transition.

use crate::prelude::*;

/// Minimum elementary stream PID (`MIN_ES_PID`, `4` — should be 32, broken muxers).
pub const MIN_ES_PID: u16 = 4;

/// Maximum elementary stream PID (`MAX_ES_PID`).
pub const MAX_ES_PID: u16 = 8190;

/// Special PID for the Program Association Table (`PAT`).
pub const TS_PID_PAT: u16 = 0x0000;

/// Special PID for base ATSC/DVB System Information (`base_si`).
pub const TS_PID_BASE_SI: u16 = 0x1FFB;

/// Special PID for MPEG-TS null / stuffing packets (`dummy`, `8191`).
pub const TS_PID_DUMMY: u16 = 0x1FFF;

/// Number of leading packet bytes retained on a PID for duplicate detection (`PREVPKTKEEPBYTES`).
pub const PREVPKTKEEPBYTES: usize = 16;

/// PID flag mask: no flags set (`FLAGS_NONE`).
pub const FLAGS_NONE: u8 = 0;

/// PID flag mask: packet with this PID has been observed (`FLAG_SEEN`).
pub const FLAG_SEEN: u8 = 1;

/// PID flag mask: stream on this PID is scrambled (`FLAG_SCRAMBLED`).
pub const FLAG_SCRAMBLED: u8 = 2;

/// PID flag mask: PID is selected in hardware PID filter (`FLAG_FILTERED`).
pub const FLAG_FILTERED: u8 = 4;

/// Role/type assigned to a Transport Stream PID (`ts_pid_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free = 0,
    Cat = 1,
    Pat = 2,
    Pmt = 3,
    Stream = 4,
    Si = 5,
    Psip = 6,
}

impl TsPidType {
    /// Converts a raw `u8` discriminant into a [`TsPidType`], if valid.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Free),
            1 => Some(Self::Cat),
            2 => Some(Self::Pat),
            3 => Some(Self::Pmt),
            4 => Some(Self::Stream),
            5 => Some(Self::Si),
            6 => Some(Self::Psip),
            _ => None,
        }
    }

    /// Returns the raw integer discriminant matching C `ts_pid_type_t`.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// C-name type alias for `ts_pid_type_t`.
#[allow(non_camel_case_types)]
pub type ts_pid_type_t = TsPidType;

/// Program Association Table stream state (`ts_pat_t` placeholder representation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPat {
    pub version: i32,
    pub ts_id: u16,
    pub programs: Vec<u16>,
}

/// Program Map Table stream state (`ts_pmt_t` placeholder representation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPmt {
    pub program_number: u16,
    pub version: i32,
    pub pcr_pid: u16,
    pub es_pids: Vec<u16>,
}

/// Elementary stream state (`ts_stream_t` placeholder representation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsStream {
    pub parent_pmt_program: Option<u16>,
    pub es_id: u32,
}

/// DVB/MPEG Service Information table state (`ts_si_t` placeholder representation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsSi {
    pub version: i32,
}

/// ATSC PSIP table state (`ts_psip_t` placeholder representation).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPsip {
    pub version: i32,
}

/// Safe discriminated replacement for the `ts_pid_t::u` C union.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TsPidPayload {
    #[default]
    None,
    Pat(Box<TsPat>),
    Pmt(Box<TsPmt>),
    Stream(Box<TsStream>),
    Si(Box<TsSi>),
    Psip(Box<TsPsip>),
}

impl TsPidPayload {
    pub fn as_pat(&self) -> Option<&TsPat> {
        match self {
            Self::Pat(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_pat_mut(&mut self) -> Option<&mut TsPat> {
        match self {
            Self::Pat(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_pmt(&self) -> Option<&TsPmt> {
        match self {
            Self::Pmt(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_pmt_mut(&mut self) -> Option<&mut TsPmt> {
        match self {
            Self::Pmt(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_stream(&self) -> Option<&TsStream> {
        match self {
            Self::Stream(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_stream_mut(&mut self) -> Option<&mut TsStream> {
        match self {
            Self::Stream(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_si(&self) -> Option<&TsSi> {
        match self {
            Self::Si(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_si_mut(&mut self) -> Option<&mut TsSi> {
        match self {
            Self::Si(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_psip(&self) -> Option<&TsPsip> {
        match self {
            Self::Psip(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_psip_mut(&mut self) -> Option<&mut TsPsip> {
        match self {
            Self::Psip(v) => Some(v),
            _ => None,
        }
    }
}

/// Probed elementary-stream metadata recorded during packet inspection (`ts_pid_t::probed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsPidProbed {
    pub i_fourcc: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_cat: EsCategory,
    pub i_dts_count: i32,
    pub i_pcr_count: i32,
    pub i_stream_id: u8,
}

/// Per-PID descriptor and demux tracking state (`ts_pid_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPid {
    pub i_pid: u16,
    pub i_flags: u8,
    /// Continuity counter (`0..=15`, or `0xff` before first packet / after reset).
    pub i_cc: u8,
    /// Duplicate packet counter.
    pub i_dup: u8,
    pub pid_type: TsPidType,
    pub prevpktbytes: [u8; PREVPKTKEEPBYTES],
    pub i_scramble_counter: u8,
    pub i_refcount: u16,
    pub u: TsPidPayload,
    pub probed: TsPidProbed,
}

impl Default for TsPid {
    fn default() -> Self {
        Self {
            i_pid: 0,
            i_flags: FLAGS_NONE,
            i_cc: 0,
            i_dup: 0,
            pid_type: TsPidType::Free,
            prevpktbytes: [0u8; PREVPKTKEEPBYTES],
            i_scramble_counter: 0,
            i_refcount: 0,
            u: TsPidPayload::None,
            probed: TsPidProbed::default(),
        }
    }
}

impl TsPid {
    /// Creates a new PID entry initialized as dynamically allocated in `ts_pid_Get` (`i_cc = 0xff`).
    pub fn new(i_pid: u16) -> Self {
        Self {
            i_pid,
            i_cc: 0xff,
            ..Self::default()
        }
    }

    /// Returns `true` if `FLAG_SEEN` is set (`SEEN(x)`).
    #[inline]
    pub const fn is_seen(&self) -> bool {
        (self.i_flags & FLAG_SEEN) != 0
    }

    /// Returns `true` if `FLAG_SCRAMBLED` is set (`SCRAMBLED(x)`).
    #[inline]
    pub const fn is_scrambled(&self) -> bool {
        (self.i_flags & FLAG_SCRAMBLED) != 0
    }

    /// Returns `true` if `FLAG_FILTERED` is set.
    #[inline]
    pub const fn is_filtered(&self) -> bool {
        (self.i_flags & FLAG_FILTERED) != 0
    }

    /// Resets per-PID counters, scrambling state, and type back to `TYPE_FREE` (`PIDReset`).
    pub fn reset(&mut self) {
        self.i_cc = 0xff;
        self.i_dup = 0;
        self.i_flags &= !FLAG_SCRAMBLED;
        self.pid_type = TsPidType::Free;
        self.i_scramble_counter = 0;
        self.prevpktbytes.fill(0);
    }
}

/// C-name type alias for `ts_pid_t`.
#[allow(non_camel_case_types)]
pub type ts_pid_t = TsPid;

/// Macro equivalent for `SEEN(x)`.
#[inline]
pub const fn seen(pid: &TsPid) -> bool {
    pid.is_seen()
}

/// Macro equivalent for `SCRAMBLED(x)`.
#[inline]
pub const fn scrambled(pid: &TsPid) -> bool {
    pid.is_scrambled()
}

/// Container holding common special PIDs and a sorted table of dynamically allocated PIDs (`ts_pid_list_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPidList {
    pub pat: TsPid,
    pub dummy: TsPid,
    pub base_si: TsPid,
    /// Dynamically allocated non-common PIDs kept sorted by `i_pid` (`pp_all`).
    pub all: Vec<TsPid>,
    /// Most recently accessed dynamic PID (`i_last_pid`).
    pub i_last_pid: u16,
    /// Cached index into `all` corresponding to `i_last_pid` (safe replacement for `p_last`).
    last_index: Option<usize>,
}

impl Default for TsPidList {
    fn default() -> Self {
        let mut list = Self {
            pat: TsPid::default(),
            dummy: TsPid::default(),
            base_si: TsPid::default(),
            all: Vec::new(),
            i_last_pid: 0,
            last_index: None,
        };
        ts_pid_list_init(&mut list);
        list
    }
}

/// C-name type alias for `ts_pid_list_t`.
#[allow(non_camel_case_types)]
pub type ts_pid_list_t = TsPidList;

/// Iteration cursor for [`ts_pid_next`] (`ts_pid_next_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsPidNextContext {
    pub i_pos: usize,
}

/// Initializer constant matching `ts_pid_NextContextInitValue`.
pub const TS_PID_NEXT_CONTEXT_INIT_VALUE: TsPidNextContext = TsPidNextContext { i_pos: 0 };

/// C-name type alias for `ts_pid_next_context_t`.
#[allow(non_camel_case_types)]
pub type ts_pid_next_context_t = TsPidNextContext;

/// Demuxer private state subset referenced by `ts_pid.h` (`demux_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemuxSys {
    pub b_access_control: bool,
    pub pids: TsPidList,
    /// Set of PIDs currently enabled in the hardware PID filter.
    pub hw_filtered_pids: Vec<u16>,
}

/// C-name type alias for `demux_sys_t`.
#[allow(non_camel_case_types)]
pub type demux_sys_t = DemuxSys;

/// Demuxer handle context passed to PID lifecycle helpers (`demux_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemuxContext {
    pub p_sys: DemuxSys,
    pub warnings: Vec<String>,
}

/// Initializes a [`TsPidList`] (`ts_pid_list_Init`).
pub fn ts_pid_list_init(list: &mut TsPidList) {
    list.pat = TsPid::default();
    list.dummy = TsPid {
        i_pid: TS_PID_DUMMY,
        i_flags: FLAG_SEEN,
        ..TsPid::default()
    };
    list.base_si = TsPid {
        i_pid: TS_PID_BASE_SI,
        ..TsPid::default()
    };
    list.all.clear();
    list.i_last_pid = 0;
    list.last_index = None;
}

/// Releases all dynamically allocated PIDs in `list` (`ts_pid_list_Release`).
///
/// Returns the PIDs of any entries that were not freed (`pid_type != TsPidType::Free`)
/// and records diagnostics on `demux.warnings`.
pub fn ts_pid_list_release(demux: &mut DemuxContext, list: &mut TsPidList) -> Vec<u16> {
    let mut leaked = Vec::new();
    for pid in list.all.drain(..) {
        if pid.pid_type != TsPidType::Free {
            demux.warnings.push(format!(
                "PID {} type {} not freed refcount {}",
                pid.i_pid,
                pid.pid_type.as_u8(),
                pid.i_refcount
            ));
            leaked.push(pid.i_pid);
        }
    }
    list.i_last_pid = 0;
    list.last_index = None;
    leaked
}

/// Looks up `i_pid` in `list`, creating and inserting it in sorted order if absent (`ts_pid_Get`).
pub fn ts_pid_get(list: &mut TsPidList, i_pid: u16) -> &mut TsPid {
    match i_pid {
        TS_PID_PAT => &mut list.pat,
        TS_PID_BASE_SI => &mut list.base_si,
        TS_PID_DUMMY => &mut list.dummy,
        _ => {
            let cached_idx = if list.i_last_pid == i_pid {
                list.last_index
                    .filter(|&idx| list.all.get(idx).is_some_and(|p| p.i_pid == i_pid))
            } else {
                None
            };

            let idx = match cached_idx {
                Some(idx) => idx,
                None => {
                    let pos = match list.all.binary_search_by_key(&i_pid, |p| p.i_pid) {
                        Ok(pos) => pos,
                        Err(pos) => {
                            list.all.insert(pos, TsPid::new(i_pid));
                            pos
                        }
                    };
                    list.i_last_pid = i_pid;
                    list.last_index = Some(pos);
                    pos
                }
            };

            &mut list.all[idx]
        }
    }
}

/// Looks up `i_pid` in `list` without allocating a missing entry.
pub fn ts_pid_find(list: &TsPidList, i_pid: u16) -> Option<&TsPid> {
    match i_pid {
        TS_PID_PAT => Some(&list.pat),
        TS_PID_BASE_SI => Some(&list.base_si),
        TS_PID_DUMMY => Some(&list.dummy),
        _ => list
            .all
            .binary_search_by_key(&i_pid, |p| p.i_pid)
            .ok()
            .map(|idx| &list.all[idx]),
    }
}

/// Iterates over dynamically allocated non-common PIDs in `list` (`ts_pid_Next`).
///
/// Returns `None` once all entries in `list.all` have been visited.
pub fn ts_pid_next<'a>(list: &'a TsPidList, ctx: &mut TsPidNextContext) -> Option<&'a TsPid> {
    if ctx.i_pos < list.all.len() {
        let pid = &list.all[ctx.i_pos];
        ctx.i_pos += 1;
        Some(pid)
    } else {
        None
    }
}

/// Mutable variant of [`ts_pid_next`].
pub fn ts_pid_next_mut<'a>(
    list: &'a mut TsPidList,
    ctx: &mut TsPidNextContext,
) -> Option<&'a mut TsPid> {
    if ctx.i_pos < list.all.len() {
        let idx = ctx.i_pos;
        ctx.i_pos += 1;
        Some(&mut list.all[idx])
    } else {
        None
    }
}

/// Legacy macro helper equivalent (`GetPID(p_sys, i_pid)`).
#[inline]
pub fn get_pid(sys: &mut DemuxSys, i_pid: u16) -> &mut TsPid {
    ts_pid_get(&mut sys.pids, i_pid)
}

/// Synchronizes hardware PID filtering state for `pid` (`UpdateHWFilter`).
///
/// Returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) when `sys.b_access_control` is `false`.
pub fn update_hw_filter(sys: &mut DemuxSys, pid: &TsPid) -> VlcResult<()> {
    if !sys.b_access_control {
        return Err(VlcError::Generic(
            "hardware PID access control is not active".to_string(),
        ));
    }

    let enabled = pid.is_filtered();
    match sys.hw_filtered_pids.binary_search(&pid.i_pid) {
        Ok(pos) if !enabled => {
            sys.hw_filtered_pids.remove(pos);
        }
        Err(pos) if enabled => {
            sys.hw_filtered_pids.insert(pos, pid.i_pid);
        }
        _ => {}
    }
    Ok(())
}

/// Updates `FLAG_FILTERED` on `pid` and propagates to [`update_hw_filter`] (`SetPIDFilter`).
pub fn set_pid_filter(sys: &mut DemuxSys, pid: &mut TsPid, selected: bool) -> VlcResult<()> {
    if selected {
        pid.i_flags |= FLAG_FILTERED;
    } else {
        pid.i_flags &= !FLAG_FILTERED;
    }
    update_hw_filter(sys, pid)
}

/// Configures `pid` with `pid_type` and increments its reference count (`PIDSetup`).
///
/// Mirrors `modules/demux/mpeg/ts_pid.c`:
/// - Rejects self-parenting (`pid` and `parent` having the same PID) and the dummy PID (`0x1FFF`).
/// - On first setup (`i_refcount == 0`): allocates the typed payload, increments `i_refcount`,
///   and assigns `pid.pid_type` (note `TsPidType::Free` resets and returns `true`; `TsPidType::Cat`
///   returns `true` immediately without payload allocation).
/// - On subsequent setup with the same `pid_type` and `i_refcount < u16::MAX`: increments `i_refcount`.
/// - On type mismatch: logs a warning on `demux` and returns `false`.
pub fn pid_setup(
    demux: &mut DemuxContext,
    pid_type: TsPidType,
    pid: &mut TsPid,
    parent: Option<&TsPid>,
) -> bool {
    if parent.is_some_and(|p| p.i_pid == pid.i_pid) || pid.i_pid == TS_PID_DUMMY {
        return false;
    }

    if pid.i_refcount == 0 {
        if pid.pid_type != TsPidType::Free {
            demux.warnings.push(format!(
                "PID {} expected FREE before setup, found {:?}",
                pid.i_pid, pid.pid_type
            ));
            return false;
        }

        match pid_type {
            TsPidType::Free => {
                pid.reset();
                return true;
            }
            TsPidType::Cat => {
                return true;
            }
            TsPidType::Pat => {
                pid.reset();
                pid.u = TsPidPayload::Pat(Box::default());
            }
            TsPidType::Pmt => {
                pid.reset();
                pid.u = TsPidPayload::Pmt(Box::default());
            }
            TsPidType::Stream => {
                let parent_pmt_program = match parent.map(|p| &p.u) {
                    Some(TsPidPayload::Pmt(pmt)) => Some(pmt.program_number),
                    _ => {
                        demux.warnings.push(format!(
                            "Cannot setup STREAM PID {} without PMT parent",
                            pid.i_pid
                        ));
                        return false;
                    }
                };
                pid.reset();
                pid.u = TsPidPayload::Stream(Box::new(TsStream {
                    parent_pmt_program,
                    es_id: 0,
                }));
            }
            TsPidType::Si => {
                pid.reset();
                pid.u = TsPidPayload::Si(Box::default());
            }
            TsPidType::Psip => {
                pid.reset();
                pid.u = TsPidPayload::Psip(Box::default());
            }
        }

        pid.i_refcount += 1;
        pid.pid_type = pid_type;
        true
    } else if pid.pid_type == pid_type && pid.i_refcount < u16::MAX {
        pid.i_refcount += 1;
        true
    } else {
        if pid.pid_type != TsPidType::Free {
            demux.warnings.push(format!(
                "Tried to redeclare pid {} with another type",
                pid.i_pid
            ));
        }
        false
    }
}

/// Decrements `pid.i_refcount` and tears down payload/filter state when it reaches zero (`PIDRelease`).
pub fn pid_release(demux: &mut DemuxContext, pid: &mut TsPid) {
    if pid.i_refcount == 0 {
        return;
    }

    pid.i_refcount -= 1;

    if pid.i_refcount == 0 {
        pid.u = TsPidPayload::None;
        let _ = set_pid_filter(&mut demux.p_sys, pid, false);
        pid.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_flag_helpers() {
        assert_eq!(MIN_ES_PID, 4);
        assert_eq!(MAX_ES_PID, 8190);
        assert_eq!(PREVPKTKEEPBYTES, 16);
        assert_eq!(FLAGS_NONE, 0);
        assert_eq!(FLAG_SEEN, 1);
        assert_eq!(FLAG_SCRAMBLED, 2);
        assert_eq!(FLAG_FILTERED, 4);

        let mut pid = TsPid::new(100);
        assert!(!seen(&pid));
        assert!(!scrambled(&pid));
        pid.i_flags |= FLAG_SEEN | FLAG_SCRAMBLED;
        assert!(seen(&pid));
        assert!(scrambled(&pid));
        assert!(!pid.is_filtered());
        pid.reset();
        assert!(!scrambled(&pid));
        assert!(seen(&pid));
        assert_eq!(pid.i_cc, 0xff);
        assert_eq!(pid.pid_type, TsPidType::Free);
    }

    #[test]
    fn test_pid_list_get_sorted_and_next_iteration() {
        let mut list = TsPidList::default();
        assert_eq!(list.dummy.i_pid, TS_PID_DUMMY);
        assert!(seen(&list.dummy));
        assert_eq!(list.base_si.i_pid, TS_PID_BASE_SI);

        assert_eq!(ts_pid_get(&mut list, 0).i_pid, TS_PID_PAT);
        assert_eq!(ts_pid_get(&mut list, 0x1FFB).i_pid, TS_PID_BASE_SI);
        assert_eq!(ts_pid_get(&mut list, 0x1FFF).i_pid, TS_PID_DUMMY);

        // Insert out of order and verify sorted storage + LRU cache hit.
        for &p in &[256u16, 48, 512, 128] {
            let entry = ts_pid_get(&mut list, p);
            assert_eq!(entry.i_pid, p);
            assert_eq!(entry.i_cc, 0xff);
            entry.i_flags |= FLAG_SEEN;
        }
        assert!(seen(ts_pid_get(&mut list, 128)));

        let mut ctx = TS_PID_NEXT_CONTEXT_INIT_VALUE;
        let mut visited = Vec::new();
        while let Some(pid) = ts_pid_next(&list, &mut ctx) {
            visited.push(pid.i_pid);
        }
        assert_eq!(visited, vec![48, 128, 256, 512]);
        assert!(ts_pid_next(&list, &mut ctx).is_none());
    }

    #[test]
    fn test_pid_setup_refcount_and_release() {
        let mut demux = DemuxContext::default();
        let mut pmt_pid = TsPid::new(100);
        let mut es_pid = TsPid::new(101);
        let mut dummy = TsPid {
            i_pid: TS_PID_DUMMY,
            ..TsPid::default()
        };

        assert!(!pid_setup(&mut demux, TsPidType::Pat, &mut dummy, None));
        assert!(pid_setup(&mut demux, TsPidType::Pmt, &mut pmt_pid, None));
        if let Some(pmt) = pmt_pid.u.as_pmt_mut() {
            pmt.program_number = 7;
        }

        // Stream setup requires PMT parent and supports shared refcounting.
        assert!(!pid_setup(&mut demux, TsPidType::Stream, &mut es_pid, None));
        assert!(pid_setup(
            &mut demux,
            TsPidType::Stream,
            &mut es_pid,
            Some(&pmt_pid)
        ));
        assert!(pid_setup(
            &mut demux,
            TsPidType::Stream,
            &mut es_pid,
            Some(&pmt_pid)
        ));
        assert_eq!(es_pid.i_refcount, 2);
        assert_eq!(
            es_pid.u.as_stream().and_then(|s| s.parent_pmt_program),
            Some(7)
        );
        // Redeclaring with a different type fails.
        assert!(!pid_setup(&mut demux, TsPidType::Si, &mut es_pid, None));

        pid_release(&mut demux, &mut es_pid);
        assert_eq!(es_pid.i_refcount, 1);
        assert_eq!(es_pid.pid_type, TsPidType::Stream);

        pid_release(&mut demux, &mut es_pid);
        assert_eq!(es_pid.i_refcount, 0);
        assert_eq!(es_pid.pid_type, TsPidType::Free);
        assert_eq!(es_pid.u, TsPidPayload::None);
    }

    #[test]
    fn test_hw_filter_and_list_release() {
        let mut demux = DemuxContext::default();
        let mut pid = TsPid::new(200);

        // Disabled access control returns VLC_EGENERIC equivalent.
        assert!(set_pid_filter(&mut demux.p_sys, &mut pid, true).is_err());
        assert!(pid.is_filtered());

        demux.p_sys.b_access_control = true;
        assert!(update_hw_filter(&mut demux.p_sys, &pid).is_ok());
        assert_eq!(demux.p_sys.hw_filtered_pids, vec![200]);

        assert!(set_pid_filter(&mut demux.p_sys, &mut pid, false).is_ok());
        assert!(!pid.is_filtered());
        assert!(demux.p_sys.hw_filtered_pids.is_empty());

        let mut list = TsPidList::default();
        let active = ts_pid_get(&mut list, 300);
        assert!(pid_setup(&mut demux, TsPidType::Si, active, None));
        let leaked = ts_pid_list_release(&mut demux, &mut list);
        assert_eq!(leaked, vec![300]);
        assert!(list.all.is_empty());
    }
}
