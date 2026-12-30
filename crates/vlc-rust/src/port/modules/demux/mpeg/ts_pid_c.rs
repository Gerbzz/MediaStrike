//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_pid.c`.
//!
//! Transport Stream PID list management, reference-counted PID setup/teardown,
//! sorted dynamic PID lookup/insertion, iteration, and hardware PID filtering.
//!
//! Upstream provenance: `modules/demux/mpeg/ts_pid.c` (Copyright (C) 2004-2016
//! VLC authors and VideoLAN), licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::collections::HashMap;

use crate::prelude::*;

/// Allocation chunk size used when growing the dynamic PID table (`PID_ALLOC_CHUNK`).
pub const PID_ALLOC_CHUNK: usize = 16;

/// Number of trailing bytes retained from the previous TS packet for duplicate detection (`PREVPKTKEEPBYTES`).
pub const PREVPKTKEEPBYTES: usize = 16;

/// Minimum elementary stream PID (`MIN_ES_PID`).
pub const MIN_ES_PID: u16 = 4;

/// Maximum elementary stream PID (`MAX_ES_PID`).
pub const MAX_ES_PID: u16 = 8190;

/// Program Association Table PID.
pub const PID_PAT: u16 = 0x0000;

/// ATSC PSIP base SI PID (`0x1FFB`).
pub const PID_BASE_SI: u16 = 0x1FFB;

/// Null / stuffing dummy PID (`0x1FFF` / `8191`).
pub const PID_DUMMY: u16 = 0x1FFF;

/// Initial continuity counter value before any packet is observed.
pub const TS_CC_UNSET: u8 = 0xff;

/// PID flag constants (`enum { FLAGS_NONE, FLAG_SEEN, FLAG_SCRAMBLED, FLAG_FILTERED }`).
pub const FLAGS_NONE: u8 = 0;
pub const FLAG_SEEN: u8 = 1;
pub const FLAG_SCRAMBLED: u8 = 2;
pub const FLAG_FILTERED: u8 = 4;

/// Transport Stream PID role (`ts_pid_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// Program Association Table state (`ts_pat_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPat {
    pub id: u64,
    pub version: Option<u8>,
    pub ts_id: u16,
}

/// Program Map Table state (`ts_pmt_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPmt {
    pub id: u64,
    pub program_number: u16,
    pub pcr_pid: u16,
}

/// Elementary stream state (`ts_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsStream {
    pub id: u64,
    pub parent_pmt_id: u64,
}

/// DVB/MPEG Service Information table state (`ts_si_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsSi {
    pub id: u64,
}

/// ATSC Program and System Information Protocol state (`ts_psip_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPsip {
    pub id: u64,
}

/// Type-safe replacement for the C `ts_pid_t::u` pointer union.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum TsPidPayload {
    #[default]
    None,
    Pat(TsPat),
    Pmt(TsPmt),
    Stream(TsStream),
    Si(TsSi),
    Psip(TsPsip),
}

/// Probed stream metadata associated with a PID (`ts_pid_t::probed`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPidProbed {
    pub i_fourcc: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_cat: EsCategory,
    pub i_dts_count: i32,
    pub i_pcr_count: i32,
    pub i_stream_id: u8,
}

/// Descriptor and state for a single MPEG-TS PID (`ts_pid_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPid {
    pub i_pid: u16,
    pub i_flags: u8,
    pub i_cc: u8,
    pub i_dup: u8,
    pub pid_type: TsPidType,
    pub prevpktbytes: [u8; PREVPKTKEEPBYTES],
    pub i_scramble_counter: u8,
    pub i_refcount: u16,
    pub payload: TsPidPayload,
    pub probed: TsPidProbed,
}

impl Default for TsPid {
    fn default() -> Self {
        Self::new(0)
    }
}

impl TsPid {
    /// Creates a new unreferenced `TsPid` for `i_pid`.
    pub fn new(i_pid: u16) -> Self {
        Self {
            i_pid,
            i_flags: FLAGS_NONE,
            i_cc: 0,
            i_dup: 0,
            pid_type: TsPidType::Free,
            prevpktbytes: [0u8; PREVPKTKEEPBYTES],
            i_scramble_counter: 0,
            i_refcount: 0,
            payload: TsPidPayload::None,
            probed: TsPidProbed::default(),
        }
    }

    /// Equivalent to `SEEN(pid)`.
    pub const fn is_seen(&self) -> bool {
        (self.i_flags & FLAG_SEEN) != 0
    }

    /// Equivalent to `SCRAMBLED(*pid)`.
    pub const fn is_scrambled(&self) -> bool {
        (self.i_flags & FLAG_SCRAMBLED) != 0
    }

    /// Returns whether `FLAG_FILTERED` is active on this PID.
    pub const fn is_filtered(&self) -> bool {
        (self.i_flags & FLAG_FILTERED) != 0
    }

    /// Returns a reference to the attached `TsPmt` if this PID holds a PMT.
    pub fn pmt(&self) -> Option<&TsPmt> {
        match &self.payload {
            TsPidPayload::Pmt(pmt) => Some(pmt),
            _ => None,
        }
    }

    /// Returns a reference to the attached `TsPat` if this PID holds a PAT.
    pub fn pat(&self) -> Option<&TsPat> {
        match &self.payload {
            TsPidPayload::Pat(pat) => Some(pat),
            _ => None,
        }
    }

    /// Returns a reference to the attached `TsStream` if this PID holds a stream.
    pub fn stream(&self) -> Option<&TsStream> {
        match &self.payload {
            TsPidPayload::Stream(stream) => Some(stream),
            _ => None,
        }
    }
}

/// Container for all fixed and dynamically discovered TS PIDs (`ts_pid_list_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPidList {
    pub pat: TsPid,
    pub dummy: TsPid,
    pub base_si: TsPid,
    /// Dynamically allocated non-common PIDs kept sorted by `i_pid`.
    pub all: Vec<TsPid>,
    /// Last-recently-used non-common PID number (`i_last_pid`).
    pub i_last_pid: u16,
    /// Index into `all` corresponding to `i_last_pid` (`p_last`).
    pub last_index: Option<usize>,
}

impl Default for TsPidList {
    fn default() -> Self {
        let mut list = Self {
            pat: TsPid::new(PID_PAT),
            dummy: TsPid::new(PID_DUMMY),
            base_si: TsPid::new(PID_BASE_SI),
            all: Vec::new(),
            i_last_pid: 0,
            last_index: None,
        };
        ts_pid_list_init(&mut list);
        list
    }
}

impl TsPidList {
    /// Creates an initialized `TsPidList`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of dynamically allocated non-common PIDs (`i_all`).
    pub fn len(&self) -> usize {
        self.all.len()
    }

    /// Returns `true` if no dynamic PIDs have been allocated yet.
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

/// Cursor context for `ts_pid_next` (`ts_pid_next_context_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsPidNextContext {
    pub i_pos: usize,
}

/// Initializer value matching `ts_pid_NextContextInitValue`.
pub const TS_PID_NEXT_CONTEXT_INIT: TsPidNextContext = TsPidNextContext { i_pos: 0 };

/// Tracks hardware PID filter calls issued via `STREAM_SET_PRIVATE_ID_STATE`.
#[derive(Debug, Clone, Default)]
pub struct TsStreamControl {
    pub filtered_pids: HashMap<u16, bool>,
    pub control_history: Vec<(u16, bool)>,
    pub force_control_error: Option<VlcError>,
}

impl TsStreamControl {
    /// Applies `STREAM_SET_PRIVATE_ID_STATE` for `i_pid`.
    pub fn set_private_id_state(&mut self, i_pid: u16, selected: bool) -> VlcResult<()> {
        if let Some(err) = &self.force_control_error {
            return Err(err.clone());
        }
        self.filtered_pids.insert(i_pid, selected);
        self.control_history.push((i_pid, selected));
        Ok(())
    }
}

/// Transport Stream demuxer internal state (`demux_sys_t` subset needed by `ts_pid`).
#[derive(Debug, Clone, Default)]
pub struct DemuxSys {
    pub stream: TsStreamControl,
    pub pids: TsPidList,
    pub b_access_control: bool,
}

/// Demuxer context (`demux_t` subset needed by `ts_pid`).
#[derive(Debug, Clone, Default)]
pub struct Demux {
    pub sys: DemuxSys,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub next_object_id: u64,
    pub live_pat_count: usize,
    pub live_pmt_count: usize,
    pub live_stream_count: usize,
    pub live_si_count: usize,
    pub live_psip_count: usize,
    /// Optional fault injection for testing `ts_*_New` allocation failures.
    pub fail_next_alloc: bool,
}

impl Demux {
    /// Creates a new `Demux` with an initialized PID list.
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> Option<u64> {
        if self.fail_next_alloc {
            self.fail_next_alloc = false;
            return None;
        }
        self.next_object_id = self.next_object_id.saturating_add(1);
        Some(self.next_object_id)
    }

    fn msg_warn(&mut self, msg: String) {
        self.warnings.push(msg);
    }

    fn msg_err(&mut self, msg: String) {
        self.errors.push(msg);
    }

    /// Convenience helper calling `ts_pid_list_release` on `self.sys.pids`.
    pub fn release_pid_list(&mut self) {
        let mut pids = std::mem::take(&mut self.sys.pids);
        ts_pid_list_release(self, &mut pids);
        self.sys.pids = pids;
    }

    /// Convenience helper calling `pid_setup` for PIDs owned inside `self.sys.pids`.
    pub fn pid_setup_by_id(
        &mut self,
        pid_type: TsPidType,
        pid_id: u16,
        parent_id: Option<u16>,
    ) -> bool {
        if parent_id == Some(pid_id) || pid_id == PID_DUMMY {
            return false;
        }
        let parent_clone = parent_id.map(|id| ts_pid_get(&mut self.sys.pids, id).clone());
        let mut pid = std::mem::replace(ts_pid_get(&mut self.sys.pids, pid_id), TsPid::new(pid_id));
        let ok = pid_setup(self, pid_type, &mut pid, parent_clone.as_ref());
        *ts_pid_get(&mut self.sys.pids, pid_id) = pid;
        ok
    }

    /// Convenience helper calling `pid_release` for a PID owned inside `self.sys.pids`.
    pub fn pid_release_by_id(&mut self, pid_id: u16) {
        let mut pid = std::mem::replace(ts_pid_get(&mut self.sys.pids, pid_id), TsPid::new(pid_id));
        pid_release(self, &mut pid);
        *ts_pid_get(&mut self.sys.pids, pid_id) = pid;
    }

    /// Convenience helper calling `set_pid_filter` for a PID owned inside `self.sys.pids`.
    pub fn set_pid_filter_by_id(&mut self, pid_id: u16, selected: bool) -> VlcResult<()> {
        let pid = ts_pid_get(&mut self.sys.pids, pid_id);
        set_pid_filter_parts(
            self.sys.b_access_control,
            &mut self.sys.stream,
            pid,
            selected,
        )
    }
}

/// Allocates a new PAT object (`ts_pat_New`).
pub fn ts_pat_new(demux: &mut Demux) -> Option<TsPat> {
    let id = demux.alloc_id()?;
    demux.live_pat_count += 1;
    Some(TsPat {
        id,
        ..TsPat::default()
    })
}

/// Destroys a PAT object (`ts_pat_Del`).
pub fn ts_pat_del(demux: &mut Demux, _pat: TsPat) {
    demux.live_pat_count = demux.live_pat_count.saturating_sub(1);
}

/// Allocates a new PMT object (`ts_pmt_New`).
pub fn ts_pmt_new(demux: &mut Demux) -> Option<TsPmt> {
    let id = demux.alloc_id()?;
    demux.live_pmt_count += 1;
    Some(TsPmt {
        id,
        ..TsPmt::default()
    })
}

/// Destroys a PMT object (`ts_pmt_Del`).
pub fn ts_pmt_del(demux: &mut Demux, _pmt: TsPmt) {
    demux.live_pmt_count = demux.live_pmt_count.saturating_sub(1);
}

/// Allocates a new elementary stream object (`ts_stream_New`).
pub fn ts_stream_new(demux: &mut Demux, pmt: &TsPmt) -> Option<TsStream> {
    let id = demux.alloc_id()?;
    demux.live_stream_count += 1;
    Some(TsStream {
        id,
        parent_pmt_id: pmt.id,
    })
}

/// Destroys an elementary stream object (`ts_stream_Del`).
pub fn ts_stream_del(demux: &mut Demux, _stream: TsStream) {
    demux.live_stream_count = demux.live_stream_count.saturating_sub(1);
}

/// Allocates a new SI object (`ts_si_New`).
pub fn ts_si_new(demux: &mut Demux) -> Option<TsSi> {
    let id = demux.alloc_id()?;
    demux.live_si_count += 1;
    Some(TsSi { id })
}

/// Destroys an SI object (`ts_si_Del`).
pub fn ts_si_del(demux: &mut Demux, _si: TsSi) {
    demux.live_si_count = demux.live_si_count.saturating_sub(1);
}

/// Allocates a new PSIP object (`ts_psip_New`).
pub fn ts_psip_new(demux: &mut Demux) -> Option<TsPsip> {
    let id = demux.alloc_id()?;
    demux.live_psip_count += 1;
    Some(TsPsip { id })
}

/// Destroys a PSIP object (`ts_psip_Del`).
pub fn ts_psip_del(demux: &mut Demux, _psip: TsPsip) {
    demux.live_psip_count = demux.live_psip_count.saturating_sub(1);
}

/// Initializes a `TsPidList` (`ts_pid_list_Init`).
pub fn ts_pid_list_init(list: &mut TsPidList) {
    list.pat = TsPid::new(PID_PAT);
    list.dummy = TsPid::new(PID_DUMMY);
    list.dummy.i_flags = FLAG_SEEN;
    list.base_si = TsPid::new(PID_BASE_SI);
    list.all.clear();
    list.i_last_pid = 0;
    list.last_index = None;
}

/// Releases all dynamically allocated PIDs in `list`, logging errors for unfreed PIDs (`ts_pid_list_Release`).
pub fn ts_pid_list_release(demux: &mut Demux, list: &mut TsPidList) {
    for pid in list.all.drain(..) {
        if pid.pid_type != TsPidType::Free {
            demux.msg_err(format!(
                "PID {} type {} not freed refcount {}",
                pid.i_pid, pid.pid_type as u8, pid.i_refcount
            ));
        }
    }
    list.i_last_pid = 0;
    list.last_index = None;
}

/// Looks up an existing PID without creating a new entry.
pub fn ts_pid_find(list: &TsPidList, i_pid: u16) -> Option<&TsPid> {
    match i_pid {
        PID_PAT => Some(&list.pat),
        PID_BASE_SI => Some(&list.base_si),
        PID_DUMMY => Some(&list.dummy),
        _ => {
            if list.i_last_pid == i_pid {
                if let Some(idx) = list.last_index {
                    if let Some(pid) = list.all.get(idx) {
                        if pid.i_pid == i_pid {
                            return Some(pid);
                        }
                    }
                }
            }
            list.all
                .binary_search_by_key(&i_pid, |p| p.i_pid)
                .ok()
                .map(|idx| &list.all[idx])
        }
    }
}

/// Retrieves a PID from `list`, creating and inserting it in sorted order if absent (`ts_pid_Get`).
pub fn ts_pid_get(list: &mut TsPidList, i_pid: u16) -> &mut TsPid {
    match i_pid {
        PID_PAT => return &mut list.pat,
        PID_BASE_SI => return &mut list.base_si,
        PID_DUMMY => return &mut list.dummy,
        _ => {
            if list.i_last_pid == i_pid {
                if let Some(idx) = list.last_index {
                    if list.all.get(idx).is_some_and(|p| p.i_pid == i_pid) {
                        return &mut list.all[idx];
                    }
                }
            }
        }
    }

    let idx = match list.all.binary_search_by_key(&i_pid, |p| p.i_pid) {
        Ok(found) => found,
        Err(insert_idx) => {
            if list.all.len() == list.all.capacity() {
                list.all.reserve(PID_ALLOC_CHUNK);
            }
            let mut pid = TsPid::new(i_pid);
            pid.i_cc = TS_CC_UNSET;
            list.all.insert(insert_idx, pid);
            insert_idx
        }
    };

    list.last_index = Some(idx);
    list.i_last_pid = i_pid;
    &mut list.all[idx]
}

/// Iterates over dynamically allocated PIDs in `list` (`ts_pid_Next`).
pub fn ts_pid_next<'a>(list: &'a TsPidList, ctx: &mut TsPidNextContext) -> Option<&'a TsPid> {
    if ctx.i_pos < list.all.len() {
        let idx = ctx.i_pos;
        ctx.i_pos += 1;
        Some(&list.all[idx])
    } else {
        None
    }
}

/// Mutable iterator step over dynamically allocated PIDs in `list`.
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

/// Resets per-PID packet tracking fields once reference count reaches zero (`PIDReset`).
fn pid_reset(pid: &mut TsPid) {
    assert_eq!(pid.i_refcount, 0);
    pid.i_cc = TS_CC_UNSET;
    pid.i_dup = 0;
    pid.i_flags &= !FLAG_SCRAMBLED;
    pid.pid_type = TsPidType::Free;
    pid.i_scramble_counter = 0;
    pid.prevpktbytes = [0u8; PREVPKTKEEPBYTES];
}

/// Configures or increments the reference count for `pid` (`PIDSetup`).
pub fn pid_setup(
    demux: &mut Demux,
    pid_type: TsPidType,
    pid: &mut TsPid,
    parent: Option<&TsPid>,
) -> bool {
    if parent.is_some_and(|p| p.i_pid == pid.i_pid) || pid.i_pid == PID_DUMMY {
        return false;
    }

    if pid.i_refcount == 0 {
        assert_eq!(pid.pid_type, TsPidType::Free);
        match pid_type {
            TsPidType::Free => {
                pid_reset(pid);
                return true;
            }
            TsPidType::Cat => {
                return true;
            }
            TsPidType::Pat => {
                pid_reset(pid);
                let Some(pat) = ts_pat_new(demux) else {
                    return false;
                };
                pid.payload = TsPidPayload::Pat(pat);
            }
            TsPidType::Pmt => {
                pid_reset(pid);
                let Some(pmt) = ts_pmt_new(demux) else {
                    return false;
                };
                pid.payload = TsPidPayload::Pmt(pmt);
            }
            TsPidType::Stream => {
                pid_reset(pid);
                let Some(pmt) = parent.and_then(|p| p.pmt()) else {
                    return false;
                };
                let Some(stream) = ts_stream_new(demux, pmt) else {
                    return false;
                };
                pid.payload = TsPidPayload::Stream(stream);
            }
            TsPidType::Si => {
                pid_reset(pid);
                let Some(si) = ts_si_new(demux) else {
                    return false;
                };
                pid.payload = TsPidPayload::Si(si);
            }
            TsPidType::Psip => {
                pid_reset(pid);
                let Some(psip) = ts_psip_new(demux) else {
                    return false;
                };
                pid.payload = TsPidPayload::Psip(psip);
            }
        }

        pid.i_refcount += 1;
        pid.pid_type = pid_type;
    } else if pid.pid_type == pid_type && pid.i_refcount < u16::MAX {
        pid.i_refcount += 1;
    } else {
        if pid.pid_type != TsPidType::Free {
            demux.msg_warn(format!(
                "Tried to redeclare pid {} with another type",
                pid.i_pid
            ));
        }
        return false;
    }

    true
}

/// Decrements the reference count on `pid` and tears down its payload when it hits 0 (`PIDRelease`).
pub fn pid_release(demux: &mut Demux, pid: &mut TsPid) {
    if pid.i_refcount == 0 {
        assert_eq!(pid.pid_type, TsPidType::Free);
        return;
    } else if pid.i_refcount == 1 {
        pid.i_refcount -= 1;
    } else {
        assert!(pid.pid_type != TsPidType::Free && pid.pid_type != TsPidType::Pat);
        pid.i_refcount -= 1;
    }

    if pid.i_refcount == 0 {
        let payload = std::mem::take(&mut pid.payload);
        match (pid.pid_type, payload) {
            (TsPidType::Free, _) => {
                unreachable!("cannot release TYPE_FREE PID with non-zero refcount");
            }
            (TsPidType::Cat, _) => {}
            (TsPidType::Pat, TsPidPayload::Pat(pat)) => ts_pat_del(demux, pat),
            (TsPidType::Pmt, TsPidPayload::Pmt(pmt)) => ts_pmt_del(demux, pmt),
            (TsPidType::Stream, TsPidPayload::Stream(stream)) => ts_stream_del(demux, stream),
            (TsPidType::Si, TsPidPayload::Si(si)) => ts_si_del(demux, si),
            (TsPidType::Psip, TsPidPayload::Psip(psip)) => ts_psip_del(demux, psip),
            _ => {}
        }

        let _ = set_pid_filter_parts(
            demux.sys.b_access_control,
            &mut demux.sys.stream,
            pid,
            false,
        );
        pid_reset(pid);
    }
}

fn update_hw_filter_parts(
    b_access_control: bool,
    stream: &mut TsStreamControl,
    pid: &TsPid,
) -> VlcResult<()> {
    if !b_access_control {
        return Err(VlcError::Generic("access control disabled".to_string()));
    }

    stream.set_private_id_state(pid.i_pid, (pid.i_flags & FLAG_FILTERED) != 0)
}

fn set_pid_filter_parts(
    b_access_control: bool,
    stream: &mut TsStreamControl,
    pid: &mut TsPid,
    selected: bool,
) -> VlcResult<()> {
    if selected {
        pid.i_flags |= FLAG_FILTERED;
    } else {
        pid.i_flags &= !FLAG_FILTERED;
    }

    update_hw_filter_parts(b_access_control, stream, pid)
}

/// Synchronizes hardware PID filtering state with `pid`'s `FLAG_FILTERED` bit (`UpdateHWFilter`).
pub fn update_hw_filter(sys: &mut DemuxSys, pid: &TsPid) -> VlcResult<()> {
    update_hw_filter_parts(sys.b_access_control, &mut sys.stream, pid)
}

/// Enables or disables hardware filtering on `pid` (`SetPIDFilter`).
pub fn set_pid_filter(sys: &mut DemuxSys, pid: &mut TsPid, selected: bool) -> VlcResult<()> {
    set_pid_filter_parts(sys.b_access_control, &mut sys.stream, pid, selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_pids_and_sorted_dynamic_lookup() {
        let mut list = TsPidList::new();
        assert_eq!(list.pat.i_pid, PID_PAT);
        assert_eq!(list.base_si.i_pid, PID_BASE_SI);
        assert_eq!(list.dummy.i_pid, PID_DUMMY);
        assert!(list.dummy.is_seen());

        assert_eq!(ts_pid_get(&mut list, 0).i_pid, 0);
        assert_eq!(ts_pid_get(&mut list, PID_BASE_SI).i_pid, PID_BASE_SI);
        assert_eq!(ts_pid_get(&mut list, PID_DUMMY).i_pid, PID_DUMMY);
        assert!(list.is_empty());

        for pid_num in [256u16, 17, 1024, 64, 17] {
            let p = ts_pid_get(&mut list, pid_num);
            assert_eq!(p.i_pid, pid_num);
            assert_eq!(p.i_cc, TS_CC_UNSET);
        }

        // Fast-path LRU cache hit on repeated lookup of 17.
        assert_eq!(list.i_last_pid, 17);
        assert_eq!(ts_pid_get(&mut list, 17).i_pid, 17);

        let mut ctx = TS_PID_NEXT_CONTEXT_INIT;
        let mut seen = Vec::new();
        while let Some(p) = ts_pid_next(&list, &mut ctx) {
            seen.push(p.i_pid);
        }
        assert_eq!(seen, vec![17, 64, 256, 1024]);
        assert!(ts_pid_next(&list, &mut ctx).is_none());
    }

    #[test]
    fn setup_refcounting_and_release_lifecycle() {
        let mut demux = Demux::new();
        demux.sys.b_access_control = true;

        // Dummy PID and self-parenting are rejected.
        assert!(!demux.pid_setup_by_id(TsPidType::Pat, PID_DUMMY, None));
        assert!(!demux.pid_setup_by_id(TsPidType::Pmt, 100, Some(100)));

        // PAT setup and release.
        assert!(demux.pid_setup_by_id(TsPidType::Pat, PID_PAT, None));
        assert_eq!(demux.live_pat_count, 1);

        // PMT + shared stream PID referenced twice.
        assert!(demux.pid_setup_by_id(TsPidType::Pmt, 0x100, None));
        assert_eq!(demux.live_pmt_count, 1);
        assert!(demux.pid_setup_by_id(TsPidType::Stream, 0x101, Some(0x100)));
        assert!(demux.pid_setup_by_id(TsPidType::Stream, 0x101, Some(0x100)));
        assert_eq!(demux.live_stream_count, 1);
        assert_eq!(ts_pid_get(&mut demux.sys.pids, 0x101).i_refcount, 2);

        // Redeclaring with a different type fails with warning.
        assert!(!demux.pid_setup_by_id(TsPidType::Pmt, 0x101, None));
        assert_eq!(demux.warnings.len(), 1);

        // Enable HW filter, then release twice -> resets PID and disables HW filter.
        assert!(demux.set_pid_filter_by_id(0x101, true).is_ok());
        assert!(ts_pid_get(&mut demux.sys.pids, 0x101).is_filtered());
        ts_pid_get(&mut demux.sys.pids, 0x101).i_flags |= FLAG_SCRAMBLED | FLAG_SEEN;
        ts_pid_get(&mut demux.sys.pids, 0x101).prevpktbytes = [0x47; PREVPKTKEEPBYTES];

        demux.pid_release_by_id(0x101);
        assert_eq!(ts_pid_get(&mut demux.sys.pids, 0x101).i_refcount, 1);
        assert_eq!(demux.live_stream_count, 1);

        demux.pid_release_by_id(0x101);
        assert_eq!(demux.live_stream_count, 0);
        let pid_101 = ts_pid_get(&mut demux.sys.pids, 0x101);
        assert_eq!(pid_101.pid_type, TsPidType::Free);
        assert_eq!(pid_101.i_refcount, 0);
        assert_eq!(pid_101.i_cc, TS_CC_UNSET);
        assert!(!pid_101.is_scrambled());
        assert!(!pid_101.is_filtered());
        assert!(pid_101.is_seen());
        assert_eq!(pid_101.prevpktbytes, [0u8; PREVPKTKEEPBYTES]);
        assert_eq!(demux.sys.stream.filtered_pids.get(&0x101), Some(&false));

        demux.pid_release_by_id(0x100);
        demux.pid_release_by_id(PID_PAT);
        demux.release_pid_list();
        assert!(demux.errors.is_empty());
    }

    #[test]
    fn list_release_logs_unfreed_pids_and_hw_filter_requires_access_control() {
        let mut demux = Demux::new();
        let pid_200 = ts_pid_get(&mut demux.sys.pids, 200).clone();
        assert!(matches!(
            update_hw_filter(&mut demux.sys, &pid_200),
            Err(VlcError::Generic(_))
        ));

        assert!(demux.pid_setup_by_id(TsPidType::Si, 200, None));
        assert_eq!(demux.live_si_count, 1);

        // Releasing list before PIDRelease records an error diagnostic.
        demux.release_pid_list();
        assert_eq!(demux.errors.len(), 1);
        assert!(demux.errors[0].contains("PID 200"));
        assert!(demux.sys.pids.is_empty());
    }
}
