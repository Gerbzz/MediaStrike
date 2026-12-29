//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements the self-contained `DummyEsOut` mock ES output sink,
//! the adaptive `FakeEsOut` / `FakeEsOutId` / `CommandsQueue` / `CommandsFactory`
//! plumbing exercised by the upstream test suite, and the four upstream test
//! checks (`check0`, `check1`, `check2`, `check3`, orchestrated by
//! [`fake_es_out_test`]).

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::{
    EsCategory, VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcFourcc, VlcFrame, VlcMeta, VlcResult,
    VlcTick, vlc_tick_from_ms, vlc_tick_from_sec,
};

/// Standard VLC fourcc constants referenced by `FakeEsOut.cpp` and `FakeESOutID.cpp`.
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"vc-1");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

/// ES priority constants matching `vlc_es.h`.
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;

/// 33-bit MPEG-TS PCR rollover period in `vlc_tick_t` units (`0x1FFFFFFFF * 100 / 9`).
pub const MPEGTS_ROLLOVER: VlcTick = 0x1_FFFF_FFFF_i64 * 100 / 9;
/// Half of the 33-bit MPEG-TS PCR rollover period (`0x0FFFFFFFF * 100 / 9`).
pub const MPEGTS_HALFROLL: VlcTick = 0x0_FFFF_FFFF_i64 * 100 / 9;

/// Equivalent of upstream `#define TMS(t) (VLC_TICK_0 + VLC_TICK_FROM_MS(t))`.
#[inline]
pub const fn tms(ms: i64) -> VlcTick {
    VLC_TICK_0 + vlc_tick_from_ms(ms)
}

/// Equivalent of upstream `#define DMS(t) (VLC_TICK_FROM_MS(t))`.
#[inline]
pub const fn dms(ms: i64) -> VlcTick {
    vlc_tick_from_ms(ms)
}

/// Equivalent of upstream `#define FROM_MPEGTS(x) (INT64_C(x) * 100 / 9)`.
#[inline]
pub const fn from_mpegts(x: i64) -> VlcTick {
    x * 100 / 9
}

/// Equivalent of upstream `const Times drainTimes(SegmentTimes(), std::numeric_limits<vlc_tick_t>::max());`.
pub const DRAIN_TIMES: Times = Times {
    continuous: i64::MAX,
    segment: SegmentTimes::invalid(),
};

/// Elementary stream format descriptor (`es_format_t` subset needed by adaptive ES plumbing).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub group: i32,
    pub id: i32,
    pub priority: i32,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
    pub audio_rate: u32,
}

impl EsFormat {
    /// Initializes an `EsFormat` matching `es_format_Init`.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            group: 0,
            id: -1,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            profile: -1,
            level: -1,
            extra: Vec::new(),
            audio_rate: 0,
        }
    }

    /// Resets format fields matching `es_format_Clean` + `es_format_Init`.
    pub fn reinit(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self::new(cat, codec);
    }

    /// Mirrors `es_format_IsSimilar` for elementary stream compatibility checks.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Audio => self.audio_rate == other.audio_rate,
            EsCategory::Video | EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => true,
        }
    }
}

/// Segment-relative demux, media, and display timestamps (`adaptive::SegmentTimes`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct SegmentTimes {
    pub demux: VlcTick,
    pub media: VlcTick,
    pub display: VlcTick,
}

impl SegmentTimes {
    pub const fn invalid() -> Self {
        Self {
            demux: VLC_TICK_INVALID,
            media: VLC_TICK_INVALID,
            display: VLC_TICK_INVALID,
        }
    }

    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    pub fn offset_by(&mut self, v: VlcTick) {
        if v == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux += v;
        }
        if self.media != VLC_TICK_INVALID {
            self.media += v;
        }
        if self.display != VLC_TICK_INVALID {
            self.display += v;
        }
    }
}

impl Default for SegmentTimes {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Combined continuous and segment-relative timestamps (`adaptive::Times`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Times {
    pub continuous: VlcTick,
    pub segment: SegmentTimes,
}

impl Times {
    pub const fn invalid() -> Self {
        Self {
            continuous: VLC_TICK_INVALID,
            segment: SegmentTimes::invalid(),
        }
    }

    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    pub fn offset_by(&mut self, v: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous += v;
        }
        self.segment.offset_by(v);
    }
}

impl Default for Times {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Synchronization reference pair `(sequence, Times)` (`adaptive::SynchronizationReference`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SynchronizationReference {
    pub sequence: u64,
    pub times: Times,
}

impl SynchronizationReference {
    pub const fn new(sequence: u64, times: Times) -> Self {
        Self { sequence, times }
    }
}

/// Source sequence identifier (`adaptive::SrcID`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct SrcId(u64);

static NEXT_SRC_ID: AtomicU64 = AtomicU64::new(1);

impl SrcId {
    pub fn make() -> Self {
        Self(NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed))
    }

    pub const fn dummy() -> Self {
        Self(0)
    }
}

/// Simplified ES type (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EsType {
    Video,
    Audio,
    Other,
}

/// Opaque handle representing a downstream `es_out_id_t *`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct RealEsId(pub u64);

/// Control queries forwarded to an `EsOut` sink (`es_out_query_e`).
#[derive(Debug, Clone)]
pub enum EsOutControlQuery {
    SetPcr(VlcTick),
    SetGroupPcr(i32, VlcTick),
    SetEs(RealEsId),
    SetEsDefault(RealEsId),
    SetEsState(RealEsId, bool),
    GetEsState(RealEsId),
    SetEsFmt(RealEsId, EsFormat),
    SetGroupMeta(i32, VlcMeta),
}

/// Result returned by [`EsOut::control`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EsOutControlResult {
    Success,
    EsState(bool),
}

/// Downstream ES output interface (`es_out_t` + `es_out_callbacks`).
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId>;
    fn send(&mut self, id: RealEsId, block: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: RealEsId);
    fn control(&mut self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult>;
    fn destroy(&mut self);
}

/// Recorded elementary stream entry in [`DummyEsOut`] (`DummyEsOut::ES`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyEs {
    pub id: RealEsId,
    pub fmt: EsFormat,
    pub b_selected: bool,
}

impl DummyEs {
    pub fn new(id: RealEsId, fmt: &EsFormat) -> Self {
        Self {
            id,
            fmt: fmt.clone(),
            b_selected: false,
        }
    }
}

/// In-memory mock `es_out_t` implementation ported from `DummyEsOut` in `FakeEsOut.cpp`.
#[derive(Debug)]
pub struct DummyEsOut {
    pub dts: VlcTick,
    pub pts: VlcTick,
    pub pcr: VlcTick,
    pub eslist: Vec<DummyEs>,
    next_id: u64,
}

impl Default for DummyEsOut {
    fn default() -> Self {
        Self::new()
    }
}

impl DummyEsOut {
    pub fn new() -> Self {
        let mut out = Self {
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
            pcr: VLC_TICK_INVALID,
            eslist: Vec::new(),
            next_id: 1,
        };
        out.reset();
        out
    }

    /// Resets timestamps and clears all registered elementary streams.
    pub fn reset(&mut self) {
        self.dts = VLC_TICK_INVALID;
        self.pts = VLC_TICK_INVALID;
        self.pcr = VLC_TICK_INVALID;
        self.eslist.clear();
    }
}

impl EsOut for DummyEsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId> {
        let id = RealEsId(self.next_id);
        self.next_id += 1;
        self.eslist.push(DummyEs::new(id, fmt));
        Some(id)
    }

    fn send(&mut self, _id: RealEsId, block: VlcFrame) -> VlcResult<()> {
        self.dts = block.dts;
        self.pts = block.pts;
        Ok(())
    }

    fn del(&mut self, id: RealEsId) {
        if let Some(pos) = self.eslist.iter().position(|e| e.id == id) {
            self.eslist.remove(pos);
        } else {
            debug_assert!(false, "DummyEsOut::del called on unknown ES id {:?}", id);
        }
    }

    fn control(&mut self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult> {
        match query {
            EsOutControlQuery::SetPcr(pcr) | EsOutControlQuery::SetGroupPcr(_, pcr) => {
                self.pcr = pcr;
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::SetEs(id) => {
                let target_cat = self
                    .eslist
                    .iter()
                    .find(|e| e.id == id)
                    .map(|e| e.fmt.cat)
                    .ok_or_else(|| VlcError::NotFound("unknown ES id".to_string()))?;
                for e in &mut self.eslist {
                    if e.fmt.cat == target_cat {
                        e.b_selected = e.id == id;
                    }
                }
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::SetEsState(id, selected) => {
                let entry = self
                    .eslist
                    .iter_mut()
                    .find(|e| e.id == id)
                    .ok_or_else(|| VlcError::Generic("unknown ES id".to_string()))?;
                entry.b_selected = selected;
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::GetEsState(id) => {
                let entry = self
                    .eslist
                    .iter()
                    .find(|e| e.id == id)
                    .ok_or_else(|| VlcError::Generic("unknown ES id".to_string()))?;
                Ok(EsOutControlResult::EsState(entry.b_selected))
            }
            EsOutControlQuery::SetEsFmt(id, fmt) => {
                let entry = self
                    .eslist
                    .iter_mut()
                    .find(|e| e.id == id)
                    .ok_or_else(|| VlcError::Generic("unknown ES id".to_string()))?;
                entry.fmt = fmt;
                Ok(EsOutControlResult::Success)
            }
            _ => Err(VlcError::Generic("unsupported DummyEsOut control".to_string())),
        }
    }

    fn destroy(&mut self) {}
}

/// Interface for enriching elementary stream formats (`ExtraFMTInfoInterface`).
pub trait ExtraFmtInfoProvider {
    fn fill_extra_fmt_info(&self, fmt: &mut EsFormat);
}

/// Fake elementary stream identifier (`adaptive::FakeESOutID`).
#[derive(Debug)]
pub struct FakeEsOutId {
    fake_es_out: Weak<RefCell<FakeEsOutInner>>,
    real_es_id: Option<RealEsId>,
    fmt: EsFormat,
    pending_delete: bool,
    src_id: SrcId,
}

impl FakeEsOutId {
    /// Creates a new `FakeEsOutId` with a freshly generated `SrcId`.
    pub fn new(fake_es: &FakeEsOut, fmt: &EsFormat) -> Self {
        Self::with_src_id(fake_es, fmt, SrcId::make())
    }

    /// Creates a new `FakeEsOutId` bound to an explicit `SrcId`.
    pub fn with_src_id(fake_es: &FakeEsOut, fmt: &EsFormat, src_id: SrcId) -> Self {
        Self {
            fake_es_out: Rc::downgrade(&fake_es.inner),
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id,
        }
    }

    pub fn set_real_es_id(&mut self, real_id: Option<RealEsId>) {
        self.real_es_id = real_id;
    }

    pub fn real_es_id(&self) -> Option<RealEsId> {
        self.real_es_id
    }

    pub fn fmt(&self) -> &EsFormat {
        &self.fmt
    }

    pub fn es_type(&self) -> EsType {
        match self.fmt.cat {
            EsCategory::Video => EsType::Video,
            EsCategory::Audio => EsType::Audio,
            _ => EsType::Other,
        }
    }

    pub fn set_scheduled_for_deletion(&mut self) {
        self.pending_delete = true;
    }

    pub fn scheduled_for_deletion(&self) -> bool {
        self.pending_delete
    }

    /// Checks whether `other` can reuse this ES slot (`FakeESOutID::isCompatible`).
    pub fn is_compatible(&self, other: &FakeEsOutId) -> bool {
        if other.src_id != self.src_id {
            return false;
        }
        if other.fmt.cat != self.fmt.cat
            || self.fmt.codec != other.fmt.codec
            || self.fmt.original_fourcc != other.fmt.original_fourcc
        {
            return false;
        }
        if self.fmt.extra.is_empty() != other.fmt.extra.is_empty() {
            return false;
        }
        if self.fmt.profile != other.fmt.profile || self.fmt.level != other.fmt.level {
            return false;
        }

        if self.fmt.codec == VLC_CODEC_H264
            || self.fmt.codec == VLC_CODEC_HEVC
            || self.fmt.codec == VLC_CODEC_VC1
            || self.fmt.codec == VLC_CODEC_AV1
        {
            if !self.fmt.extra.is_empty()
                && !other.fmt.extra.is_empty()
                && self.fmt.extra.len() == other.fmt.extra.len()
            {
                return self.fmt.extra == other.fmt.extra;
            }
            return false;
        }

        if self.fmt.cat == EsCategory::Audio {
            if self.fmt.audio_rate != other.fmt.audio_rate {
                return false;
            }
            if !self.fmt.extra.is_empty() && self.fmt.extra != other.fmt.extra {
                return false;
            }
        }

        self.fmt.is_similar(&other.fmt)
    }

    pub fn owner(&self) -> Option<Rc<RefCell<FakeEsOutInner>>> {
        self.fake_es_out.upgrade()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum CommandKind {
    Add,
    Del,
    Destroy,
    Send,
    Discontinuity,
    Milestone,
    Progress,
    SetGroupPcr,
    SetGroupMeta,
}

#[derive(Debug)]
enum EsCommand {
    Send {
        es_id: Rc<RefCell<FakeEsOutId>>,
        times: Times,
        block: VlcFrame,
    },
    Del {
        es_id: Rc<RefCell<FakeEsOutId>>,
    },
    Add {
        es_id: Rc<RefCell<FakeEsOutId>>,
    },
    ControlPcr {
        #[allow(dead_code)]
        group: i32,
        times: Times,
    },
    Destroy,
    ControlResetPcr,
    Meta {
        out: Weak<RefCell<FakeEsOutInner>>,
        group: i32,
        meta: VlcMeta,
    },
    Milestone {
        out: Weak<RefCell<FakeEsOutInner>>,
    },
    MediaProgress {
        times: Times,
    },
}

impl EsCommand {
    fn kind(&self) -> CommandKind {
        match self {
            Self::Send { .. } => CommandKind::Send,
            Self::Del { .. } => CommandKind::Del,
            Self::Add { .. } => CommandKind::Add,
            Self::ControlPcr { .. } => CommandKind::SetGroupPcr,
            Self::Destroy => CommandKind::Destroy,
            Self::ControlResetPcr => CommandKind::Discontinuity,
            Self::Meta { .. } => CommandKind::SetGroupMeta,
            Self::Milestone { .. } => CommandKind::Milestone,
            Self::MediaProgress { .. } => CommandKind::Progress,
        }
    }

    fn times(&self) -> Times {
        match self {
            Self::Send { times, .. }
            | Self::ControlPcr { times, .. }
            | Self::MediaProgress { times } => *times,
            _ => Times::invalid(),
        }
    }

    fn execute(self) {
        match self {
            Self::Send { es_id, block, .. } => {
                let owner = es_id.borrow().owner();
                if let Some(inner) = owner {
                    inner.borrow_mut().send_data(&es_id, block);
                }
            }
            Self::Del { es_id } => {
                let owner = es_id.borrow().owner();
                if let Some(inner) = owner {
                    inner.borrow_mut().recycle(&es_id);
                }
            }
            Self::Add { es_id } => {
                let owner = es_id.borrow().owner();
                if let Some(inner) = owner {
                    inner.borrow_mut().create_or_recycle_real_es_id(&es_id);
                }
            }
            Self::Meta { out, group, meta } => {
                if let Some(inner) = out.upgrade() {
                    inner.borrow_mut().send_meta(group, &meta);
                }
            }
            Self::Milestone { out } => {
                if let Some(inner) = out.upgrade() {
                    inner.borrow_mut().milestone_reached();
                }
            }
            Self::ControlPcr { .. }
            | Self::Destroy
            | Self::ControlResetPcr
            | Self::MediaProgress { .. } => {}
        }
    }
}

#[derive(Debug)]
struct QueueEntry {
    seq: u64,
    cmd: EsCommand,
}

fn compare_commands(a: &QueueEntry, b: &QueueEntry) -> std::cmp::Ordering {
    let ta = a.cmd.times().continuous;
    let tb = b.cmd.times().continuous;
    if ta == tb {
        if a.cmd.kind() == CommandKind::SetGroupPcr
            && b.cmd.kind() == CommandKind::Send
            && a.seq < b.seq
        {
            return std::cmp::Ordering::Greater;
        }
        if b.cmd.kind() == CommandKind::SetGroupPcr
            && a.cmd.kind() == CommandKind::Send
            && b.seq < a.seq
        {
            return std::cmp::Ordering::Less;
        }
        a.seq.cmp(&b.seq)
    } else if ta == VLC_TICK_INVALID || tb == VLC_TICK_INVALID {
        a.seq.cmp(&b.seq)
    } else {
        ta.cmp(&tb)
    }
}

/// Ordered command queue (`adaptive::CommandsQueue`).
#[derive(Debug)]
pub struct CommandsQueue {
    b_draining: bool,
    b_drop: bool,
    b_eof: bool,
    incoming: Vec<QueueEntry>,
    commands: VecDeque<QueueEntry>,
    bufferinglevel_media: SegmentTimes,
    bufferinglevel: Times,
    pcr: Times,
    nextsequence: u64,
}

impl Default for CommandsQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandsQueue {
    pub fn new() -> Self {
        Self {
            b_draining: false,
            b_drop: false,
            b_eof: false,
            incoming: Vec::new(),
            commands: VecDeque::new(),
            bufferinglevel_media: SegmentTimes::invalid(),
            bufferinglevel: Times::invalid(),
            pcr: Times::invalid(),
            nextsequence: 0,
        }
    }

    pub fn set_drop(&mut self, b: bool) {
        self.b_drop = b;
    }

    pub fn set_draining(&mut self) {
        self.locked_commit();
        self.b_draining = !self.commands.is_empty();
    }

    pub fn is_draining(&self) -> bool {
        self.b_draining
    }

    pub fn set_eof(&mut self, b: bool) {
        self.b_eof = b;
        if self.b_eof {
            self.set_draining();
        } else {
            self.b_draining = false;
        }
    }

    pub fn is_eof(&self) -> bool {
        self.b_eof
    }

    fn next_seq(&mut self) -> u64 {
        let s = self.nextsequence;
        self.nextsequence += 1;
        s
    }

    fn schedule(&mut self, command: EsCommand) {
        if self.b_drop {
            return;
        }
        match command.kind() {
            CommandKind::Progress => {
                self.bufferinglevel_media = command.times().segment;
            }
            CommandKind::SetGroupPcr => {
                if command.times().continuous != VLC_TICK_INVALID {
                    self.bufferinglevel = command.times();
                    self.locked_commit();
                } else {
                    self.locked_commit();
                    if let Some(last) = self.commands.back() {
                        if last.cmd.times().continuous != VLC_TICK_INVALID {
                            self.bufferinglevel = last.cmd.times();
                        }
                    }
                }
                let seq = self.next_seq();
                self.commands.push_back(QueueEntry { seq, cmd: command });
            }
            _ => {
                let seq = self.next_seq();
                self.incoming.push(QueueEntry { seq, cmd: command });
            }
        }
    }

    fn locked_commit(&mut self) {
        self.incoming.sort_by(compare_commands);
        for entry in self.incoming.drain(..) {
            self.commands.push_back(entry);
        }
    }

    pub fn commit(&mut self) {
        self.locked_commit();
    }

    pub fn process(&mut self, barrier: Times) -> Times {
        let mut lastdts = barrier;
        let mut disabled_esids: BTreeSet<usize> = BTreeSet::new();
        let mut b_datasent = false;

        let mut output: VecDeque<QueueEntry> = VecDeque::new();
        let mut in_queue = std::mem::take(&mut self.commands);

        while let Some(front) = in_queue.front() {
            let kind = front.cmd.kind();
            if kind == CommandKind::Del && b_datasent {
                break;
            }
            if kind == CommandKind::Discontinuity && b_datasent {
                break;
            }
            if kind == CommandKind::SetGroupPcr
                && front.cmd.times().continuous > barrier.continuous
            {
                break;
            }

            let entry = match in_queue.pop_front() {
                Some(e) => e,
                None => break,
            };
            b_datasent = true;

            if let EsCommand::Send {
                ref es_id, times, ..
            } = entry.cmd
            {
                let id = Rc::as_ptr(es_id) as usize;
                if times.continuous > barrier.continuous {
                    disabled_esids.insert(id);
                    self.commands.push_back(entry);
                } else if times.continuous == VLC_TICK_INVALID {
                    if !disabled_esids.contains(&id) {
                        output.push_back(entry);
                    } else {
                        self.commands.push_back(entry);
                    }
                } else {
                    output.push_back(entry);
                }
            } else {
                output.push_back(entry);
            }
        }

        self.commands.extend(in_queue);

        if self.commands.is_empty() && self.b_draining {
            self.b_draining = false;
        }

        while let Some(entry) = output.pop_front() {
            if entry.cmd.kind() == CommandKind::Send {
                let times = entry.cmd.times();
                if times.continuous != VLC_TICK_INVALID {
                    lastdts = times;
                }
            }
            entry.cmd.execute();
        }
        self.pcr = lastdts;
        lastdts
    }

    pub fn abort(&mut self, b_reset: bool) {
        self.incoming.clear();
        self.commands.clear();
        if b_reset {
            self.bufferinglevel = Times::invalid();
            self.bufferinglevel_media = SegmentTimes::invalid();
            self.pcr = Times::invalid();
            self.b_draining = false;
            self.b_eof = false;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty() && self.incoming.is_empty()
    }

    pub fn get_demuxed_amount(&self, from: Times) -> Times {
        let buffering_start = self.get_first_times();
        if self.bufferinglevel.continuous == VLC_TICK_INVALID
            || buffering_start.continuous == VLC_TICK_INVALID
            || from.continuous == VLC_TICK_INVALID
            || from.continuous > self.bufferinglevel.continuous
        {
            return Times::new(SegmentTimes::new(0, 0, VLC_TICK_INVALID), 0);
        }
        let mut t = self.bufferinglevel;
        t.offset_by(-from.continuous);
        t
    }

    pub fn get_demuxed_media_amount(&self, from: Times) -> Times {
        if from.continuous == VLC_TICK_INVALID
            || self.bufferinglevel_media.media == VLC_TICK_INVALID
            || from.segment.media > self.bufferinglevel_media.media
        {
            return Times::new(SegmentTimes::new(0, 0, VLC_TICK_INVALID), 0);
        }
        let mut t = from;
        t.offset_by(self.bufferinglevel_media.media - from.segment.media - from.segment.media);
        t
    }

    pub fn get_buffering_level(&self) -> Times {
        self.bufferinglevel
    }

    pub fn get_first_times(&self) -> Times {
        let mut first = self.pcr;
        for entry in &self.commands {
            let times = entry.cmd.times();
            if times.continuous != VLC_TICK_INVALID {
                if times.continuous < first.continuous || first.continuous == VLC_TICK_INVALID {
                    first = times;
                }
                break;
            }
        }
        first
    }

    pub fn get_pcr(&self) -> Times {
        self.pcr
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct TimestampMapping {
    timestamp: VlcTick,
    b_timestamp_set: bool,
    b_offset_calculated: bool,
}

impl Default for TimestampMapping {
    fn default() -> Self {
        Self {
            timestamp: VLC_TICK_INVALID,
            b_timestamp_set: false,
            b_offset_calculated: false,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum PcrStatus {
    WaitingFirst,
    Evaluating,
    Valid,
    Broken,
}

/// Internal state of [`FakeEsOut`], shared weakly with queued commands.
pub struct FakeEsOutInner {
    real_es_out: Rc<RefCell<dyn EsOut>>,
    extrainfo: Option<Box<dyn ExtraFmtInfoProvider>>,
    commandsqueue: Rc<RefCell<CommandsQueue>>,
    associated: TimestampMapping,
    expected: TimestampMapping,
    timestamps_offset: VlcTick,
    priority: i32,
    b_in_commands_group: bool,
    pcrstatus: PcrStatus,
    pcrcomparison: VlcTick,
    fakeesidlist: Vec<Rc<RefCell<FakeEsOutId>>>,
    recycle_candidates: Vec<Rc<RefCell<FakeEsOutId>>>,
    declared: Vec<Rc<RefCell<FakeEsOutId>>>,
    start_times: SegmentTimes,
    synchronization_reference: SynchronizationReference,
    src_id: SrcId,
}

impl std::fmt::Debug for FakeEsOutInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeEsOutInner")
            .field("timestamps_offset", &self.timestamps_offset)
            .field("priority", &self.priority)
            .field("pcrstatus", &self.pcrstatus)
            .field("fakeesidlist_len", &self.fakeesidlist.len())
            .field("recycle_candidates_len", &self.recycle_candidates.len())
            .field("declared_len", &self.declared.len())
            .finish()
    }
}

impl FakeEsOutInner {
    fn create_new_id(
        &self,
        self_weak: Weak<RefCell<FakeEsOutInner>>,
        fmt: &EsFormat,
    ) -> Rc<RefCell<FakeEsOutId>> {
        let mut fmtcopy = fmt.clone();
        fmtcopy.group = 0;
        fmtcopy.id = -1;
        fmtcopy.priority = self.priority;
        if let Some(ref extra) = self.extrainfo {
            extra.fill_extra_fmt_info(&mut fmtcopy);
        }
        Rc::new(RefCell::new(FakeEsOutId {
            fake_es_out: self_weak,
            real_es_id: None,
            fmt: fmtcopy,
            pending_delete: false,
            src_id: self.src_id,
        }))
    }

    fn has_selected_es_id(&self, real_id: Option<RealEsId>) -> bool {
        let Some(id) = real_id else {
            return false;
        };
        matches!(
            self.real_es_out
                .borrow_mut()
                .control(EsOutControlQuery::GetEsState(id)),
            Ok(EsOutControlResult::EsState(true))
        )
    }

    fn create_or_recycle_real_es_id(&mut self, es_id: &Rc<RefCell<FakeEsOutId>>) {
        let mut declared = std::mem::take(&mut self.declared);
        declared.append(&mut self.recycle_candidates);
        self.recycle_candidates = declared;

        let b_replace_es = true;
        let mut b_preexisting = false;
        let mut b_select = false;
        let mut realid: Option<RealEsId> = None;

        let es_cat = es_id.borrow().fmt.cat;
        let mut matched_idx: Option<usize> = None;

        for (idx, cand_rc) in self.recycle_candidates.iter().enumerate() {
            let cand = cand_rc.borrow();
            if cand.is_compatible(&es_id.borrow()) {
                realid = cand.real_es_id();
                matched_idx = Some(idx);
                break;
            } else if cand.fmt.cat == es_cat && cand.real_es_id().is_some() {
                if b_replace_es {
                    b_preexisting = true;
                    if !b_select {
                        b_select = self.has_selected_es_id(cand.real_es_id());
                    }
                } else {
                    realid = cand.real_es_id();
                    if let Some(rid) = realid {
                        let _ = self
                            .real_es_out
                            .borrow_mut()
                            .control(EsOutControlQuery::SetEsFmt(rid, es_id.borrow().fmt.clone()));
                    }
                    matched_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = matched_idx {
            let cand_rc = self.recycle_candidates.remove(idx);
            cand_rc.borrow_mut().set_real_es_id(None);
        }

        if realid.is_none() {
            let mut fmt = es_id.borrow().fmt.clone();
            if b_preexisting && !b_select {
                fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
            } else {
                fmt.priority = self.priority;
            }
            realid = self.real_es_out.borrow_mut().add(&fmt);
            if b_preexisting && b_select {
                if let Some(rid) = realid {
                    let _ = self
                        .real_es_out
                        .borrow_mut()
                        .control(EsOutControlQuery::SetEs(rid));
                }
            }
        }

        es_id.borrow_mut().set_real_es_id(realid);
    }

    fn send_data(&mut self, id: &Rc<RefCell<FakeEsOutId>>, block: VlcFrame) {
        self.gc();
        let real_id = id.borrow().real_es_id();
        if let Some(rid) = real_id {
            let _ = self.real_es_out.borrow_mut().send(rid, block);
        }
        self.gc();
    }

    fn send_meta(&mut self, group: i32, meta: &VlcMeta) {
        let _ = self
            .real_es_out
            .borrow_mut()
            .control(EsOutControlQuery::SetGroupMeta(group, meta.clone()));
    }

    fn recycle(&mut self, id: &Rc<RefCell<FakeEsOutId>>) {
        if let Some(pos) = self
            .fakeesidlist
            .iter()
            .position(|entry| Rc::ptr_eq(entry, id))
        {
            let removed = self.fakeesidlist.remove(pos);
            self.recycle_candidates.push(removed);
        }
    }

    fn milestone_reached(&mut self) {
        self.gc();
    }

    fn gc(&mut self) {
        let mut declared = std::mem::take(&mut self.declared);
        declared.append(&mut self.recycle_candidates);
        self.recycle_candidates = declared;

        if self.recycle_candidates.is_empty() {
            return;
        }

        for cand in self.recycle_candidates.drain(..) {
            if let Some(rid) = cand.borrow().real_es_id() {
                let mut real = self.real_es_out.borrow_mut();
                let _ = real.control(EsOutControlQuery::SetEsState(rid, false));
                real.del(rid);
            }
        }
    }

    fn recycle_all(&mut self) {
        self.commandsqueue.borrow_mut().abort(true);
        debug_assert!(self.commandsqueue.borrow().is_empty());
        self.recycle_candidates.append(&mut self.fakeesidlist);
    }

    fn schedule_necessary_milestone(&mut self, self_weak: Weak<RefCell<FakeEsOutInner>>) {
        if self.b_in_commands_group {
            self.commandsqueue
                .borrow_mut()
                .schedule(EsCommand::Milestone { out: self_weak });
            self.b_in_commands_group = false;
        }
    }

    fn fix_timestamp(&mut self, mut ts: VlcTick) -> VlcTick {
        if ts != VLC_TICK_INVALID {
            if self.associated.b_timestamp_set {
                if !self.associated.b_offset_calculated {
                    self.timestamps_offset = self.associated.timestamp - ts;
                    self.associated.b_offset_calculated = true;
                }
            } else if self.expected.b_timestamp_set
                && !self.expected.b_offset_calculated
            {
                if ts < vlc_tick_from_sec(1) {
                    self.timestamps_offset = self.expected.timestamp - ts;
                } else {
                    self.timestamps_offset = 0;
                }
                self.expected.b_offset_calculated = true;
            }
            ts += self.timestamps_offset;
        }
        ts
    }

    fn apply_timestamp_continuity(&mut self, mut ts: VlcTick) -> VlcTick {
        if ts == VLC_TICK_INVALID {
            return ts;
        }

        if self.synchronization_reference.times.segment.demux != VLC_TICK_INVALID {
            while ts - self.synchronization_reference.times.segment.demux > MPEGTS_HALFROLL {
                ts -= MPEGTS_ROLLOVER;
            }
            while self.synchronization_reference.times.segment.demux - ts > MPEGTS_HALFROLL {
                ts += MPEGTS_ROLLOVER;
            }
        }

        if self.synchronization_reference.times.segment.demux != VLC_TICK_INVALID
            && self.synchronization_reference.times.continuous != VLC_TICK_INVALID
        {
            let continuity_offset = self.synchronization_reference.times.continuous
                - self.synchronization_reference.times.segment.demux;

            if ts - self.synchronization_reference.times.segment.demux > MPEGTS_HALFROLL / 2 {
                self.synchronization_reference
                    .times
                    .offset_by(MPEGTS_HALFROLL / 2);
            }

            ts += continuity_offset;
            debug_assert!(ts >= VLC_TICK_INVALID);
        } else {
            self.synchronization_reference.times.segment = self.start_times;
            self.synchronization_reference.times.segment.demux = ts;
            self.synchronization_reference.times.continuous = ts;
        }

        ts
    }

    fn has_synchronization_reference(&self) -> bool {
        self.synchronization_reference.times.continuous != VLC_TICK_INVALID
    }
}

/// Adaptive ES output interceptor (`adaptive::FakeESOut`).
#[derive(Debug)]
pub struct FakeEsOut {
    inner: Rc<RefCell<FakeEsOutInner>>,
}

impl Drop for FakeEsOut {
    fn drop(&mut self) {
        let mut inner = self.inner.borrow_mut();
        inner.recycle_all();
        inner.gc();
    }
}

impl FakeEsOut {
    pub fn new(
        real_es_out: Rc<RefCell<dyn EsOut>>,
        commandsqueue: Rc<RefCell<CommandsQueue>>,
    ) -> Self {
        let inner = FakeEsOutInner {
            real_es_out,
            extrainfo: None,
            commandsqueue,
            associated: TimestampMapping::default(),
            expected: TimestampMapping::default(),
            timestamps_offset: 0,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            b_in_commands_group: false,
            pcrstatus: PcrStatus::Valid,
            pcrcomparison: VLC_TICK_INVALID,
            fakeesidlist: Vec::new(),
            recycle_candidates: Vec::new(),
            declared: Vec::new(),
            start_times: SegmentTimes::invalid(),
            synchronization_reference: SynchronizationReference::default(),
            src_id: SrcId::dummy(),
        };
        Self {
            inner: Rc::new(RefCell::new(inner)),
        }
    }

    pub fn commands_queue(&self) -> Rc<RefCell<CommandsQueue>> {
        Rc::clone(&self.inner.borrow().commandsqueue)
    }

    pub fn reset_timestamps(&self) {
        self.set_expected_timestamp(VLC_TICK_INVALID);
        self.set_associated_timestamp(VLC_TICK_INVALID);
        self.inner.borrow_mut().start_times = SegmentTimes::invalid();
    }

    pub fn set_expected_timestamp(&self, ts: VlcTick) {
        let mut inner = self.inner.borrow_mut();
        if ts == VLC_TICK_INVALID {
            inner.expected.b_timestamp_set = false;
            inner.timestamps_offset = 0;
        } else if !inner.expected.b_timestamp_set {
            inner.expected.b_timestamp_set = true;
            inner.expected.timestamp = ts;
            inner.expected.b_offset_calculated = false;
        }
    }

    pub fn set_associated_timestamp(&self, ts: VlcTick) {
        let mut inner = self.inner.borrow_mut();
        if ts == VLC_TICK_INVALID {
            inner.associated.b_timestamp_set = false;
            inner.timestamps_offset = 0;
        } else if !inner.associated.b_timestamp_set {
            inner.associated.b_timestamp_set = true;
            inner.associated.timestamp = ts;
            inner.associated.b_offset_calculated = false;
        }
    }

    pub fn set_associated_timestamp_mapped(&self, mpegts: VlcTick, muxed: VlcTick) {
        if mpegts == VLC_TICK_INVALID {
            self.set_associated_timestamp(mpegts);
        } else {
            let mut inner = self.inner.borrow_mut();
            inner.associated.b_timestamp_set = true;
            inner.associated.b_offset_calculated = true;
            inner.timestamps_offset = mpegts - muxed;
        }
    }

    pub fn set_extra_info_provider(&self, provider: Option<Box<dyn ExtraFmtInfoProvider>>) {
        self.inner.borrow_mut().extrainfo = provider;
    }

    pub fn set_priority(&self, priority: i32) {
        self.inner.borrow_mut().priority = priority;
    }

    pub fn es_count(&self) -> usize {
        let inner = self.inner.borrow();
        if !inner.declared.is_empty() {
            return inner.declared.len();
        }
        inner
            .fakeesidlist
            .iter()
            .filter(|id| id.borrow().real_es_id().is_some())
            .count()
    }

    pub fn has_segment_start_times(&self) -> bool {
        self.inner.borrow().start_times.media != VLC_TICK_INVALID
    }

    pub fn set_segment_start_times(&self, t: SegmentTimes) {
        self.inner.borrow_mut().start_times = t;
    }

    pub fn set_segment_progress_times(&self, t: SegmentTimes) {
        let inner = self.inner.borrow();
        inner.commandsqueue.borrow_mut().schedule(EsCommand::MediaProgress {
            times: Times::new(t, VLC_TICK_INVALID),
        });
    }

    pub fn has_synchronization_reference(&self) -> bool {
        self.inner.borrow().has_synchronization_reference()
    }

    pub fn set_synchronization_reference(&self, r: SynchronizationReference) {
        self.inner.borrow_mut().synchronization_reference = r;
    }

    pub fn set_src_id(&self, s: SrcId) {
        self.inner.borrow_mut().src_id = s;
    }

    pub fn set_pcr_trusted(&self, b: bool) {
        let mut inner = self.inner.borrow_mut();
        inner.pcrstatus = if b {
            PcrStatus::Valid
        } else {
            PcrStatus::WaitingFirst
        };
        inner.pcrcomparison = VLC_TICK_INVALID;
    }

    pub fn schedule_pcr_reset(&self) {
        let inner = self.inner.borrow();
        inner
            .commandsqueue
            .borrow_mut()
            .schedule(EsCommand::ControlResetPcr);
    }

    pub fn schedule_all_for_deletion(&self) {
        let inner = self.inner.borrow();
        for es_id in &inner.fakeesidlist {
            if !es_id.borrow().scheduled_for_deletion() {
                inner.commandsqueue.borrow_mut().schedule(EsCommand::Del {
                    es_id: Rc::clone(es_id),
                });
                es_id.borrow_mut().set_scheduled_for_deletion();
            }
        }
    }

    pub fn recycle_all(&self) {
        self.inner.borrow_mut().recycle_all();
    }

    pub fn gc(&self) {
        self.inner.borrow_mut().gc();
    }

    pub fn restarting(&self) -> bool {
        !self.inner.borrow().recycle_candidates.is_empty()
    }

    pub fn apply_timestamp_continuity(&self, ts: VlcTick) -> VlcTick {
        self.inner.borrow_mut().apply_timestamp_continuity(ts)
    }

    pub fn fix_timestamp(&self, ts: VlcTick) -> VlcTick {
        self.inner.borrow_mut().fix_timestamp(ts)
    }

    pub fn declare_es(&self, fmt: &EsFormat) {
        let weak = Rc::downgrade(&self.inner);
        let mut inner = self.inner.borrow_mut();
        if !inner.recycle_candidates.is_empty() || !inner.fakeesidlist.is_empty() {
            debug_assert!(inner.recycle_candidates.is_empty());
            debug_assert!(inner.fakeesidlist.is_empty());
            return;
        }
        let fake_id = inner.create_new_id(weak, fmt);
        let real_id = inner.real_es_out.borrow_mut().add(&fake_id.borrow().fmt);
        if let Some(rid) = real_id {
            fake_id.borrow_mut().set_real_es_id(Some(rid));
            inner.declared.insert(0, fake_id);
        }
    }

    pub fn es_out_add(&self, fmt: &EsFormat) -> Option<Rc<RefCell<FakeEsOutId>>> {
        let weak = Rc::downgrade(&self.inner);
        let mut inner = self.inner.borrow_mut();
        if fmt.cat != EsCategory::Video && fmt.cat != EsCategory::Audio && fmt.cat != EsCategory::Spu
        {
            return None;
        }

        let es_id = inner.create_new_id(weak, fmt);
        debug_assert!(!es_id.borrow().scheduled_for_deletion());
        inner.fakeesidlist.push(Rc::clone(&es_id));
        inner.commandsqueue.borrow_mut().schedule(EsCommand::Add {
            es_id: Rc::clone(&es_id),
        });
        inner.b_in_commands_group = true;
        Some(es_id)
    }

    pub fn es_out_send(
        &self,
        es_id: &Rc<RefCell<FakeEsOutId>>,
        mut block: VlcFrame,
    ) -> VlcResult<()> {
        let weak = Rc::downgrade(&self.inner);
        let mut inner = self.inner.borrow_mut();
        inner.schedule_necessary_milestone(weak);
        debug_assert!(!es_id.borrow().scheduled_for_deletion());

        block.dts = inner.fix_timestamp(block.dts);
        block.pts = inner.fix_timestamp(block.pts);

        if !inner.has_synchronization_reference() && block.dts != VLC_TICK_INVALID {
            inner.synchronization_reference.times.segment = inner.start_times;
            inner.synchronization_reference.times.continuous = block.dts;
            inner.synchronization_reference.times.segment.demux = block.dts;
            debug_assert!(inner.has_synchronization_reference());
        }

        block.dts = inner.apply_timestamp_continuity(block.dts);
        block.pts = inner.apply_timestamp_continuity(block.pts);

        let mut times = SegmentTimes::invalid();
        if block.dts != VLC_TICK_INVALID {
            times = inner.synchronization_reference.times.segment;
            times.offset_by(block.dts - times.demux);
            debug_assert!(times.media != VLC_TICK_INVALID);
            inner.pcrcomparison = block.dts;
        }

        let cont = block.dts;
        inner.commandsqueue.borrow_mut().schedule(EsCommand::Send {
            es_id: Rc::clone(es_id),
            times: Times::new(times, cont),
            block,
        });
        Ok(())
    }

    pub fn es_out_del(&self, es_id: &Rc<RefCell<FakeEsOutId>>) {
        let mut inner = self.inner.borrow_mut();
        es_id.borrow_mut().set_scheduled_for_deletion();
        inner.commandsqueue.borrow_mut().schedule(EsCommand::Del {
            es_id: Rc::clone(es_id),
        });
        inner.b_in_commands_group = true;
    }

    pub fn es_out_set_pcr(&self, pcr: VlcTick) -> VlcResult<()> {
        self.es_out_control(EsOutControlQuery::SetPcr(pcr))
            .map(|_| ())
    }

    pub fn es_out_control(&self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult> {
        let weak = Rc::downgrade(&self.inner);
        let mut inner = self.inner.borrow_mut();
        inner.schedule_necessary_milestone(weak.clone());

        match query {
            EsOutControlQuery::SetPcr(pcr_in) => {
                self.handle_pcr(&mut inner, 0, pcr_in);
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::SetGroupPcr(group, pcr_in) => {
                self.handle_pcr(&mut inner, group, pcr_in);
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::SetGroupMeta(_group, meta) => {
                inner.commandsqueue.borrow_mut().schedule(EsCommand::Meta {
                    out: weak,
                    group: -1,
                    meta,
                });
                Ok(EsOutControlResult::Success)
            }
            EsOutControlQuery::GetEsState(_) => Ok(EsOutControlResult::EsState(true)),
            EsOutControlQuery::SetEs(_)
            | EsOutControlQuery::SetEsDefault(_)
            | EsOutControlQuery::SetEsState(_, _) => Ok(EsOutControlResult::Success),
            _ => Err(VlcError::Generic("unsupported FakeEsOut control".to_string())),
        }
    }

    fn handle_pcr(&self, inner: &mut FakeEsOutInner, group: i32, pcr_in: VlcTick) {
        let mut pcr = pcr_in;
        let mut times = SegmentTimes::invalid();

        if inner.pcrstatus != PcrStatus::WaitingFirst
            && inner.synchronization_reference.times.segment.demux != VLC_TICK_INVALID
        {
            pcr = inner.fix_timestamp(pcr);
            pcr = inner.apply_timestamp_continuity(pcr);
            times = inner.synchronization_reference.times.segment;
            times.offset_by(pcr - times.demux);
        } else {
            pcr = VLC_TICK_INVALID;
        }

        if inner.pcrstatus == PcrStatus::WaitingFirst {
            inner.pcrstatus = PcrStatus::Evaluating;
        } else if inner.pcrstatus == PcrStatus::Evaluating
            && inner.pcrcomparison != VLC_TICK_INVALID
            && pcr != VLC_TICK_INVALID
        {
            if (pcr - inner.pcrcomparison).abs() > vlc_tick_from_sec(2) {
                inner.pcrstatus = PcrStatus::Broken;
            } else {
                inner.pcrstatus = PcrStatus::Valid;
            }
        }

        if inner.pcrstatus == PcrStatus::Broken {
            times = SegmentTimes::invalid();
            pcr = VLC_TICK_INVALID;
        }

        inner
            .commandsqueue
            .borrow_mut()
            .schedule(EsCommand::ControlPcr {
                group,
                times: Times::new(times, pcr),
            });
    }

    pub fn es_out_destroy(&self) {
        let weak = Rc::downgrade(&self.inner);
        let mut inner = self.inner.borrow_mut();
        inner.schedule_necessary_milestone(weak);
        inner.commandsqueue.borrow_mut().schedule(EsCommand::Destroy);
    }
}

fn expect(cond: bool, context: &str, line: u32) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "{context}: failed line {line}"
        )))
    }
}

fn enqueue(
    out: &FakeEsOut,
    id: &Rc<RefCell<FakeEsOutId>>,
    dts: VlcTick,
    pts: VlcTick,
) -> VlcResult<()> {
    let mut b = VlcFrame::new(vec![0u8; 1]);
    b.dts = dts;
    b.pts = pts;
    out.es_out_send(id, b)
}

/// Port of `check3` from `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`.
pub fn check3(dummy: &Rc<RefCell<DummyEsOut>>, fakees: &FakeEsOut) -> VlcResult<()> {
    let mut fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
    let fakeid0 = FakeEsOutId::new(fakees, &fmt);
    fmt.audio_rate = 48_000;
    let fakeid1 = FakeEsOutId::new(fakees, &fmt);
    fmt.original_fourcc = VlcFourcc(0xbeef);
    let fakeid2 = FakeEsOutId::new(fakees, &fmt);

    fmt.reinit(EsCategory::Video, VLC_CODEC_H264);
    let fakeid3 = FakeEsOutId::new(fakees, &fmt);
    fmt.codec = VLC_CODEC_MPGV;
    let fakeid4 = FakeEsOutId::new(fakees, &fmt);

    fakees.set_src_id(SrcId::make());
    let fakeid0b = FakeEsOutId::new(fakees, fakeid0.fmt());
    let fakeid4b = FakeEsOutId::new(fakees, fakeid4.fmt());

    expect(fakeid0.is_compatible(&fakeid0), "check3", line!())?;
    expect(!fakeid0.is_compatible(&fakeid1), "check3", line!())?;
    expect(fakeid1.is_compatible(&fakeid1), "check3", line!())?;
    expect(!fakeid0.is_compatible(&fakeid3), "check3", line!())?;
    expect(!fakeid1.is_compatible(&fakeid2), "check3", line!())?;
    expect(fakeid2.is_compatible(&fakeid2), "check3", line!())?;
    expect(!fakeid3.is_compatible(&fakeid3), "check3", line!())?;
    expect(!fakeid0.is_compatible(&fakeid0b), "check3", line!())?;
    expect(fakeid4.is_compatible(&fakeid4), "check3", line!())?;
    expect(!fakeid4.is_compatible(&fakeid4b), "check3", line!())?;

    fmt.reinit(EsCategory::Video, VLC_CODEC_H264);
    let id = fakees.es_out_add(&fmt);
    expect(id.is_some(), "check3", line!())?;

    expect(dummy.borrow().eslist.is_empty(), "check3", line!())?;
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    expect(
        dummy.borrow().eslist[0].fmt.codec == VLC_CODEC_H264,
        "check3",
        line!(),
    )?;
    dummy.borrow_mut().eslist[0].b_selected = true;

    fmt.reinit(EsCategory::Audio, VLC_CODEC_MP4A);
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    expect(
        dummy.borrow().eslist[0].fmt.codec == VLC_CODEC_H264,
        "check3",
        line!(),
    )?;
    expect(dummy.borrow().eslist[0].b_selected, "check3", line!())?;
    expect(
        dummy.borrow().eslist.last().map(|e| e.fmt.codec) == Some(VLC_CODEC_MP4A),
        "check3",
        line!(),
    )?;

    fakees.recycle_all();
    fmt.reinit(EsCategory::Video, VLC_CODEC_MPGV);
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 3, "check3", line!())?;
    fakees.gc();
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    expect(
        dummy.borrow().eslist[0].fmt.codec == VLC_CODEC_MPGV,
        "check3",
        line!(),
    )?;
    expect(dummy.borrow().eslist[0].b_selected, "check3", line!())?;

    fakees.recycle_all();
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    fmt.reinit(EsCategory::Video, VLC_CODEC_MPGV);
    {
        let fakeid = FakeEsOutId::new(fakees, &fmt);
        expect(fakeid.is_compatible(&fakeid), "check3", line!())?;
    }
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    fakees.gc();
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    expect(dummy.borrow().eslist[0].b_selected, "check3", line!())?;

    fakees.recycle_all();
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    fmt.reinit(EsCategory::Video, VLC_CODEC_H264);
    let _ = fakees.es_out_add(&fmt);
    fmt.reinit(EsCategory::Audio, VLC_CODEC_MP4A);
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 3, "check3", line!())?;
    fakees.gc();
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    for e in &dummy.borrow().eslist {
        if e.fmt.cat == EsCategory::Video {
            expect(e.b_selected, "check3", line!())?;
        }
    }

    fakees.set_src_id(SrcId::make());
    fakees.recycle_all();
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    fmt.reinit(EsCategory::Video, VLC_CODEC_H264);
    let _ = fakees.es_out_add(&fmt);
    fmt.reinit(EsCategory::Audio, VLC_CODEC_MP4A);
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 4, "check3", line!())?;
    fakees.gc();
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    for e in &dummy.borrow().eslist {
        if e.fmt.cat == EsCategory::Video {
            expect(e.b_selected, "check3", line!())?;
        }
    }

    fakees.recycle_all();
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    fmt.reinit(EsCategory::Audio, VLC_CODEC_MP4A);
    let _ = fakees.es_out_add(&fmt);
    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(dummy.borrow().eslist.len() == 2, "check3", line!())?;
    fakees.gc();
    expect(dummy.borrow().eslist.len() == 1, "check3", line!())?;
    expect(
        dummy.borrow().eslist[0].fmt.codec == fmt.codec,
        "check3",
        line!(),
    )?;

    Ok(())
}

/// Port of `check2` from `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`.
pub fn check2(_dummy: &Rc<RefCell<DummyEsOut>>, fakees: &FakeEsOut) -> VlcResult<()> {
    let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
    let id = fakees
        .es_out_add(&fmt)
        .ok_or_else(|| VlcError::Generic("es_out_add failed".to_string()))?;

    let mediaref = tms(10_000);
    let segment_times = SegmentTimes::new(VLC_TICK_INVALID, mediaref, mediaref);

    fakees.set_segment_start_times(segment_times);
    fakees.set_expected_timestamp(tms(60_000));

    fakees.es_out_set_pcr(tms(0))?;
    enqueue(fakees, &id, tms(0), tms(0))?;
    fakees.es_out_set_pcr(tms(5_000))?;

    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous == tms(60_000), "check2", line!())?;
    expect(first.segment.demux == tms(60_000), "check2", line!())?;
    expect(first.segment.media == mediaref, "check2", line!())?;

    fakees.reset_timestamps();
    fakees.commands_queue().borrow_mut().abort(true);

    fakees.set_segment_start_times(segment_times);
    fakees.set_expected_timestamp(tms(30_000));

    fakees.es_out_set_pcr(tms(100_000))?;
    enqueue(fakees, &id, tms(100_000), tms(100_000))?;

    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous == tms(100_000), "check2", line!())?;
    expect(first.segment.demux == tms(100_000), "check2", line!())?;

    fakees.reset_timestamps();
    fakees.commands_queue().borrow_mut().abort(true);

    fakees.set_segment_start_times(segment_times);
    fakees.set_associated_timestamp(tms(60_000));

    fakees.es_out_set_pcr(tms(100_000))?;
    enqueue(fakees, &id, tms(105_000), tms(105_000))?;
    fakees.es_out_set_pcr(tms(105_000))?;
    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous == tms(60_000), "check2", line!())?;

    fakees.reset_timestamps();
    fakees.commands_queue().borrow_mut().abort(true);

    fakees.set_segment_start_times(segment_times);
    fakees.set_associated_timestamp_mapped(tms(60_000), tms(500_000));

    enqueue(fakees, &id, tms(500_000), tms(500_000))?;
    fakees.es_out_set_pcr(tms(500_000))?;
    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous == tms(60_000), "check2", line!())?;

    fakees.set_segment_start_times(segment_times);
    fakees.set_associated_timestamp_mapped(tms(60_000), tms(500_000) + from_mpegts(0x1_FFFF_FFFF));

    enqueue(fakees, &id, tms(500_000), tms(500_000))?;
    fakees.es_out_set_pcr(tms(500_000))?;
    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous == tms(60_000), "check2", line!())?;

    Ok(())
}

/// Port of `check1` from `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`.
pub fn check1(ctx: &Rc<RefCell<DummyEsOut>>, fakees: &FakeEsOut) -> VlcResult<()> {
    let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
    let id = fakees
        .es_out_add(&fmt)
        .ok_or_else(|| VlcError::Generic("es_out_add failed".to_string()))?;

    fakees.commands_queue().borrow_mut().commit();
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);

    let mediaref = tms(10_000);
    let segment_times = SegmentTimes::new(VLC_TICK_INVALID, mediaref, mediaref);
    fakees.set_segment_start_times(segment_times);

    fakees.es_out_set_pcr(tms(0))?;
    for i in (0..=5_000).step_by(1_000) {
        enqueue(fakees, &id, tms(i), tms(i))?;
    }
    fakees.es_out_set_pcr(tms(5_000))?;

    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous != VLC_TICK_INVALID, "check1", line!())?;
    expect(first.continuous == tms(0), "check1", line!())?;
    expect(first.segment.media == mediaref, "check1", line!())?;

    expect(
        mediaref + dms(5_000)
            == fakees
                .commands_queue()
                .borrow()
                .get_buffering_level()
                .segment
                .media,
        "check1",
        line!(),
    )?;

    let mut reference = tms(0);
    fakees.reset_timestamps();
    fakees.set_segment_start_times(segment_times);
    fakees.set_synchronization_reference(SynchronizationReference::default());
    enqueue(fakees, &id, reference, reference)?;
    fakees.es_out_set_pcr(reference)?;
    expect(
        fakees
            .commands_queue()
            .borrow()
            .get_buffering_level()
            .continuous
            == reference,
        "check1",
        line!(),
    )?;
    let mut ts = tms(1_000) + from_mpegts(0x1_FFFF_FFFF);
    ts = fakees.apply_timestamp_continuity(ts);
    expect(ts == reference + dms(1_000), "check1", line!())?;

    reference = VLC_TICK_0 + from_mpegts(0x1_FFFF_FFFF) * 2;
    fakees.reset_timestamps();
    fakees.set_segment_start_times(segment_times);
    fakees.set_synchronization_reference(SynchronizationReference::default());
    enqueue(fakees, &id, reference, reference)?;
    fakees.es_out_set_pcr(reference)?;
    ts = tms(1_000) + from_mpegts(0x1_FFFF_FFFF) * 5;
    ts = fakees.apply_timestamp_continuity(ts);
    expect(ts == reference + dms(1_000), "check1", line!())?;

    reference = VLC_TICK_0 + from_mpegts(0x1_FFFF_FFFF);
    fakees.reset_timestamps();
    fakees.set_segment_start_times(segment_times);
    fakees.set_synchronization_reference(SynchronizationReference::default());
    enqueue(fakees, &id, reference, reference)?;
    fakees.es_out_set_pcr(reference)?;
    expect(
        fakees
            .commands_queue()
            .borrow()
            .get_buffering_level()
            .continuous
            == reference,
        "check1",
        line!(),
    )?;
    ts = VLC_TICK_0 + 1;
    ts = fakees.apply_timestamp_continuity(ts);
    expect(ts == reference + 1, "check1", line!())?;

    reference = VLC_TICK_0 + from_mpegts(0x1_FFFF_FFFF) * 5;
    fakees.reset_timestamps();
    fakees.set_segment_start_times(segment_times);
    fakees.set_synchronization_reference(SynchronizationReference::default());
    enqueue(fakees, &id, reference, reference)?;
    fakees.es_out_set_pcr(reference)?;
    expect(
        fakees
            .commands_queue()
            .borrow()
            .get_buffering_level()
            .continuous
            == reference,
        "check1",
        line!(),
    )?;
    ts = VLC_TICK_0 + 1 + from_mpegts(0x1_FFFF_FFFF) * 2;
    ts = fakees.apply_timestamp_continuity(ts);
    expect(ts == reference + 1, "check1", line!())?;

    reference = VLC_TICK_0 + from_mpegts(0x0_0000_FFFF);
    fakees.reset_timestamps();
    fakees.set_segment_start_times(segment_times);
    fakees.set_synchronization_reference(SynchronizationReference::default());
    enqueue(fakees, &id, reference, reference)?;
    fakees.es_out_set_pcr(reference)?;
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(
        fakees
            .commands_queue()
            .borrow()
            .get_buffering_level()
            .continuous
            == reference,
        "check1",
        line!(),
    )?;
    expect(fakees.has_synchronization_reference(), "check1", line!())?;
    expect(ctx.borrow().dts == reference, "check1", line!())?;

    ts = reference + from_mpegts(0x0_00FF_FFFF);
    enqueue(fakees, &id, ts, ts)?;
    ts = reference + from_mpegts(0x0_0FFF_FFFF);
    enqueue(fakees, &id, ts, ts)?;
    ts = reference + from_mpegts(0x0_FFFF_FFFF);
    enqueue(fakees, &id, ts, ts)?;
    ts = reference + from_mpegts(0x1_FF00_0000);
    enqueue(fakees, &id, ts, ts)?;
    fakees.es_out_set_pcr(ts)?;
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);

    ts = VLC_TICK_0 + 100;
    enqueue(fakees, &id, ts, ts)?;
    fakees.es_out_set_pcr(ts)?;
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(
        ctx.borrow().dts == ts + from_mpegts(0x1_FFFF_FFFF),
        "check1",
        line!(),
    )?;

    enqueue(
        fakees,
        &id,
        ts + from_mpegts(0x1_FFFF_FFFF) * 2,
        ts + from_mpegts(0x1_FFFF_FFFF) * 2,
    )?;
    fakees.es_out_set_pcr(ts + from_mpegts(0x1_FFFF_FFFF) * 2)?;
    fakees.commands_queue().borrow_mut().process(DRAIN_TIMES);
    expect(
        ctx.borrow().dts == ts + from_mpegts(0x1_FFFF_FFFF),
        "check1",
        line!(),
    )?;

    Ok(())
}

/// Port of `check0` from `modules/demux/adaptive/test/plumbing/FakeEsOut.cpp`.
pub fn check0(_dummy: &Rc<RefCell<DummyEsOut>>, fakees: &FakeEsOut) -> VlcResult<()> {
    let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
    let id = fakees
        .es_out_add(&fmt)
        .ok_or_else(|| VlcError::Generic("es_out_add failed".to_string()))?;

    let mediaref = tms(10_000);
    let segment_times = SegmentTimes::new(VLC_TICK_INVALID, mediaref, mediaref);
    fakees.set_segment_start_times(segment_times);

    expect(
        fakees
            .commands_queue()
            .borrow()
            .get_buffering_level()
            .segment
            .media
            == VLC_TICK_INVALID,
        "check0",
        line!(),
    )?;

    fakees.es_out_set_pcr(tms(0))?;
    for i in (0..=5_000).step_by(1_000) {
        enqueue(fakees, &id, tms(i), tms(i))?;
    }
    fakees.es_out_set_pcr(tms(5_000))?;

    let first = fakees.commands_queue().borrow().get_first_times();
    expect(first.continuous != VLC_TICK_INVALID, "check0", line!())?;
    expect(first.continuous == tms(0), "check0", line!())?;
    expect(first.segment.media == mediaref, "check0", line!())?;
    expect(
        mediaref + dms(5_000)
            == fakees
                .commands_queue()
                .borrow()
                .get_buffering_level()
                .segment
                .media,
        "check0",
        line!(),
    )?;

    Ok(())
}

/// Entry point matching `int FakeEsOut_test()` from `FakeEsOut.cpp`.
pub fn fake_es_out_test() -> VlcResult<()> {
    let dummy_es_out = Rc::new(RefCell::new(DummyEsOut::new()));
    let checks: [fn(&Rc<RefCell<DummyEsOut>>, &FakeEsOut) -> VlcResult<()>; 4] =
        [check0, check1, check2, check3];

    for check in checks {
        let queue = Rc::new(RefCell::new(CommandsQueue::new()));
        let fakees = FakeEsOut::new(dummy_es_out.clone(), queue);
        check(&dummy_es_out, &fakees)?;
        drop(fakees);
        dummy_es_out.borrow_mut().reset();
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_fake_es_out_suite() {
        assert_eq!(fake_es_out_test(), Ok(()));
    }

    #[test]
    fn test_dummy_es_out_controls_and_selection() {
        let mut dummy = DummyEsOut::new();
        assert_eq!(dummy.dts, VLC_TICK_INVALID);
        assert_eq!(dummy.pts, VLC_TICK_INVALID);
        assert_eq!(dummy.pcr, VLC_TICK_INVALID);

        let v1 = dummy
            .add(&EsFormat::new(EsCategory::Video, VLC_CODEC_H264))
            .expect("v1");
        let v2 = dummy
            .add(&EsFormat::new(EsCategory::Video, VLC_CODEC_MPGV))
            .expect("v2");
        let a1 = dummy
            .add(&EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A))
            .expect("a1");

        assert!(dummy.control(EsOutControlQuery::SetEsState(a1, true)).is_ok());
        assert!(dummy.control(EsOutControlQuery::SetEs(v2)).is_ok());

        assert_eq!(
            dummy.control(EsOutControlQuery::GetEsState(v1)),
            Ok(EsOutControlResult::EsState(false))
        );
        assert_eq!(
            dummy.control(EsOutControlQuery::GetEsState(v2)),
            Ok(EsOutControlResult::EsState(true))
        );
        assert_eq!(
            dummy.control(EsOutControlQuery::GetEsState(a1)),
            Ok(EsOutControlResult::EsState(true))
        );

        assert!(dummy.control(EsOutControlQuery::SetGroupPcr(1, tms(42))).is_ok());
        assert_eq!(dummy.pcr, tms(42));

        let mut frame = VlcFrame::new(vec![1, 2, 3]);
        frame.dts = tms(10);
        frame.pts = tms(20);
        assert!(dummy.send(v2, frame).is_ok());
        assert_eq!(dummy.dts, tms(10));
        assert_eq!(dummy.pts, tms(20));

        dummy.reset();
        assert!(dummy.eslist.is_empty());
        assert_eq!(dummy.pcr, VLC_TICK_INVALID);
    }

    #[test]
    fn test_pcr_evaluation_broken_and_trusted_states() {
        let dummy = Rc::new(RefCell::new(DummyEsOut::new()));
        let queue = Rc::new(RefCell::new(CommandsQueue::new()));
        let fakees = FakeEsOut::new(dummy, queue);

        let fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        let id = fakees.es_out_add(&fmt).expect("id");
        fakees.set_pcr_trusted(false);
        fakees.set_segment_start_times(SegmentTimes::new(VLC_TICK_INVALID, tms(0), tms(0)));

        // First PCR transitions WaitingFirst -> Evaluating and drops invalid initial PCR.
        assert!(fakees.es_out_set_pcr(tms(0)).is_ok());
        assert!(enqueue(&fakees, &id, tms(1_000), tms(1_000)).is_ok());
        // Jump > 2s transitions Evaluating -> Broken, so buffering level does not
        // advance to tms(5_000) and remains at the committed packet timestamp tms(1_000).
        assert!(fakees.es_out_set_pcr(tms(5_000)).is_ok());
        assert_eq!(
            fakees.commands_queue().borrow().get_buffering_level().continuous,
            tms(1_000)
        );

        // Re-trusting PCR allows buffering level updates again.
        fakees.set_pcr_trusted(true);
        assert!(fakees.es_out_set_pcr(tms(1_500)).is_ok());
        assert_eq!(
            fakees.commands_queue().borrow().get_buffering_level().continuous,
            tms(1_500)
        );
    }

    #[test]
    fn test_declare_es_and_reusability_h264_extradata() {
        let dummy = Rc::new(RefCell::new(DummyEsOut::new()));
        let queue = Rc::new(RefCell::new(CommandsQueue::new()));
        let fakees = FakeEsOut::new(dummy.clone(), queue);

        let mut fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        fakees.declare_es(&fmt);
        assert_eq!(fakees.es_count(), 1);
        assert_eq!(dummy.borrow().eslist.len(), 1);

        // Extra data present and identical should be compatible; empty extra should not.
        let id_no_extra = FakeEsOutId::new(&fakees, &fmt);
        assert!(!id_no_extra.is_compatible(&id_no_extra));

        fmt.extra = vec![0x01, 0x64, 0x00, 0x1f];
        let id_with_extra = FakeEsOutId::with_src_id(&fakees, &fmt, SrcId::make());
        assert!(id_with_extra.is_compatible(&id_with_extra));
    }
}
