//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/FakeESOut.hpp`.
//!
//! Copyright © 2014-2015 VideoLAN and VLC Authors
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides the adaptive streaming fake elementary-stream output
//! (`AbstractFakeEsOut`, `FakeEsOut`, `LockedFakeEsOut`) along with its
//! supporting timestamp continuity, PCR validation state machine, ES recycling,
//! and command-queue scheduling interfaces.

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Priority indicating an elementary stream should not be selected by default.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -2;

/// Minimum priority for selectable elementary streams.
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// Full 33-bit 90 kHz MPEG-TS PTS/DTS rollover period in VLC ticks (`0x1FFFFFFFF * 100 / 9`).
pub const MPEG_TS_ROLLOVER: VlcTick = 0x1_FFFF_FFFF_i64 * 100 / 9;

/// Half 33-bit 90 kHz MPEG-TS rollover threshold in VLC ticks (`0x0FFFFFFFF * 100 / 9`).
pub const MPEG_TS_HALF_ROLLOVER: VlcTick = 0x0_FFFF_FFFF_i64 * 100 / 9;

/// Maximum tolerated delta between PCR and DTS during PCR evaluation (`2 s`).
pub const PCR_EVALUATION_THRESHOLD: VlcTick = vlc_tick_from_sec(2);

static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(1);

/// Opaque handle representing a real downstream `es_out_id_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RealEsId(pub u64);

/// Source identifier matching `adaptive::SrcID`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SrcId(u32);

impl SrcId {
    /// Returns the dummy sentinel source ID (`0`).
    pub const fn dummy() -> Self {
        Self(0)
    }

    /// Allocates a new unique non-dummy source ID.
    pub fn make() -> Self {
        let mut val = NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed);
        if val == 0 {
            val = NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed);
        }
        Self(val)
    }

    /// Returns the raw numeric identifier.
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Returns `true` if this is the dummy source ID.
    pub const fn is_dummy(self) -> bool {
        self.0 == 0
    }
}

/// Elementary stream classification matching `adaptive::EsType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

impl From<EsCategory> for EsType {
    fn from(cat: EsCategory) -> Self {
        match cat {
            EsCategory::Video => Self::Video,
            EsCategory::Audio => Self::Audio,
            _ => Self::Other,
        }
    }
}

/// Elementary stream format descriptor matching `es_format_t` fields used by `FakeESOut`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub group: i32,
    pub id: i32,
    pub priority: i32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            group: 0,
            id: -1,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            extra: Vec::new(),
            language: None,
            description: None,
        }
    }
}

impl EsFormat {
    /// Creates a new format descriptor for the given category and codec FourCC.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }

    /// Checks whether two formats are compatible for real ES reuse.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.category == other.category
            && self.codec == other.codec
            && self.extra == other.extra
    }
}

/// Extra format metadata hook matching `adaptive::ExtraFMTInfoInterface`.
pub trait ExtraFmtInfoInterface: Send {
    /// Populates additional format fields (e.g., language or description) before creating a `FakeEsOutId`.
    fn fill_extra_fmt_info(&self, fmt: &mut EsFormat);
}

/// Segment demux/media/display timestamp triplet matching `adaptive::SegmentTimes`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentTimes {
    pub demux: VlcTick,
    pub media: VlcTick,
    pub display: VlcTick,
}

impl Default for SegmentTimes {
    fn default() -> Self {
        Self {
            demux: VLC_TICK_INVALID,
            media: VLC_TICK_INVALID,
            display: VLC_TICK_INVALID,
        }
    }
}

impl SegmentTimes {
    /// Constructs a `SegmentTimes` with explicit demux, media, and display ticks.
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    /// Offsets all valid (`!= VLC_TICK_INVALID`) timestamps by `delta`.
    pub fn offset_by(&mut self, delta: VlcTick) {
        if delta == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux = self.demux.saturating_add(delta);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(delta);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(delta);
        }
    }
}

/// Continuous timeline and segment times pair matching `adaptive::Times`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Times {
    pub continuous: VlcTick,
    pub segment: SegmentTimes,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            continuous: VLC_TICK_INVALID,
            segment: SegmentTimes::default(),
        }
    }
}

impl Times {
    /// Constructs `Times` from a `SegmentTimes` and continuous timestamp.
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    /// Offsets both `continuous` (if valid) and `segment` by `delta`.
    pub fn offset_by(&mut self, delta: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(delta);
        }
        self.segment.offset_by(delta);
    }
}

/// Synchronization reference matching `adaptive::SynchronizationReference` (`std::pair<uint64_t, Times>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SynchronizationReference {
    pub seq: u64,
    pub times: Times,
}

impl SynchronizationReference {
    /// Creates a new synchronization reference for sequence `seq`.
    pub const fn new(seq: u64, times: Times) -> Self {
        Self { seq, times }
    }
}

/// Abstract fake ES identifier interface matching `adaptive::AbstractFakeESOutID`.
pub trait AbstractFakeEsOutId {
    /// Returns the underlying real `es_out_id_t` if bound.
    fn real_es_id(&self) -> Option<RealEsId>;
    /// Returns the coarse ES type (`Video`, `Audio`, or `Other`).
    fn es_type(&self) -> EsType;
    /// Returns the stored elementary stream format.
    fn fmt(&self) -> &EsFormat;
    /// Returns the originating `SrcId`.
    fn src_id(&self) -> SrcId;
}

/// Concrete fake ES identifier matching `adaptive::FakeESOutID`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeEsOutId {
    pub id: u64,
    real_es_id: Option<RealEsId>,
    fmt: EsFormat,
    pending_delete: bool,
    src_id: SrcId,
}

impl FakeEsOutId {
    /// Creates a new `FakeEsOutId` with a dummy `SrcId`.
    pub fn new(id: u64, fmt: EsFormat) -> Self {
        Self::with_src_id(id, fmt, SrcId::dummy())
    }

    /// Creates a new `FakeEsOutId` tagged with `src_id`.
    pub fn with_src_id(id: u64, fmt: EsFormat, src_id: SrcId) -> Self {
        Self {
            id,
            real_es_id: None,
            fmt,
            pending_delete: false,
            src_id,
        }
    }

    /// Binds or clears the real `es_out` stream ID.
    pub fn set_real_es_id(&mut self, real_id: Option<RealEsId>) {
        self.real_es_id = real_id;
    }

    /// Returns whether this fake ES can reuse `other`'s real ES ID.
    pub fn is_compatible(&self, other: &Self) -> bool {
        self.real_es_id.is_some()
            && self.src_id == other.src_id
            && self.fmt.is_similar(&other.fmt)
    }

    /// Marks this ID as having an `EsOutDel` command queued.
    pub fn set_scheduled_for_deletion(&mut self) {
        self.pending_delete = true;
    }

    /// Returns `true` if a delete command has already been queued for this ID.
    pub const fn scheduled_for_deletion(&self) -> bool {
        self.pending_delete
    }
}

impl AbstractFakeEsOutId for FakeEsOutId {
    fn real_es_id(&self) -> Option<RealEsId> {
        self.real_es_id
    }

    fn es_type(&self) -> EsType {
        EsType::from(self.fmt.category)
    }

    fn fmt(&self) -> &EsFormat {
        &self.fmt
    }

    fn src_id(&self) -> SrcId {
        self.src_id
    }
}

/// Commands produced by `CommandsFactory` and scheduled onto `AbstractCommandsQueue`.
#[derive(Debug, Clone, PartialEq)]
pub enum FakeEsOutCommand {
    Add {
        fake_es_id: u64,
    },
    Send {
        fake_es_id: u64,
        times: SegmentTimes,
        frame: VlcFrame,
    },
    Del {
        fake_es_id: u64,
    },
    ControlPcr {
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    },
    ControlResetPcr,
    MediaProgress {
        times: SegmentTimes,
    },
    Milestone,
    Meta {
        group: i32,
        meta: VlcMeta,
    },
    Destroy,
}

/// Command queue interface matching `adaptive::AbstractCommandsQueue`.
pub trait AbstractCommandsQueue: Send {
    /// Schedules a command onto the queue.
    fn schedule(&mut self, command: FakeEsOutCommand);
    /// Aborts and optionally clears all queued commands.
    fn abort(&mut self, reset: bool);
    /// Returns `true` when no commands are queued.
    fn is_empty(&self) -> bool;
}

/// Default in-memory `AbstractCommandsQueue` implementation.
#[derive(Debug, Default)]
pub struct VecCommandsQueue {
    commands: Vec<FakeEsOutCommand>,
}

impl VecCommandsQueue {
    /// Creates an empty command queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a slice of queued commands.
    pub fn commands(&self) -> &[FakeEsOutCommand] {
        &self.commands
    }

    /// Drains all currently queued commands in FIFO order.
    pub fn drain(&mut self) -> Vec<FakeEsOutCommand> {
        std::mem::take(&mut self.commands)
    }
}

impl AbstractCommandsQueue for VecCommandsQueue {
    fn schedule(&mut self, command: FakeEsOutCommand) {
        self.commands.push(command);
    }

    fn abort(&mut self, reset: bool) {
        if reset {
            self.commands.clear();
        }
    }

    fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// Command factory interface matching `adaptive::CommandsFactory`.
pub trait CommandsFactory: Send {
    fn create_es_out_add_command(&self, fake_es_id: u64) -> Option<FakeEsOutCommand>;
    fn create_es_out_send_command(
        &self,
        fake_es_id: u64,
        times: SegmentTimes,
        frame: VlcFrame,
    ) -> Option<FakeEsOutCommand>;
    fn create_es_out_del_command(&self, fake_es_id: u64) -> Option<FakeEsOutCommand>;
    fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    ) -> Option<FakeEsOutCommand>;
    fn create_es_out_control_reset_pcr_command(&self) -> Option<FakeEsOutCommand>;
    fn create_es_out_media_progress_command(
        &self,
        times: SegmentTimes,
    ) -> Option<FakeEsOutCommand>;
    fn create_es_out_milestone_command(&self) -> Option<FakeEsOutCommand>;
    fn create_es_out_meta_command(&self, group: i32, meta: VlcMeta) -> Option<FakeEsOutCommand>;
    fn create_es_out_destroy_command(&self) -> Option<FakeEsOutCommand>;
}

/// Default `CommandsFactory` producing standard `FakeEsOutCommand` variants.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultCommandsFactory;

impl CommandsFactory for DefaultCommandsFactory {
    fn create_es_out_add_command(&self, fake_es_id: u64) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Add { fake_es_id })
    }

    fn create_es_out_send_command(
        &self,
        fake_es_id: u64,
        times: SegmentTimes,
        frame: VlcFrame,
    ) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Send {
            fake_es_id,
            times,
            frame,
        })
    }

    fn create_es_out_del_command(&self, fake_es_id: u64) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Del { fake_es_id })
    }

    fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    ) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::ControlPcr { group, times, pcr })
    }

    fn create_es_out_control_reset_pcr_command(&self) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::ControlResetPcr)
    }

    fn create_es_out_media_progress_command(
        &self,
        times: SegmentTimes,
    ) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::MediaProgress { times })
    }

    fn create_es_out_milestone_command(&self) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Milestone)
    }

    fn create_es_out_meta_command(&self, group: i32, meta: VlcMeta) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Meta { group, meta })
    }

    fn create_es_out_destroy_command(&self) -> Option<FakeEsOutCommand> {
        Some(FakeEsOutCommand::Destroy)
    }
}

/// Downstream real `es_out_t` sink used by `FakeEsOut`.
pub trait RealEsOut: Send {
    fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId>;
    fn send(&mut self, id: RealEsId, frame: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: RealEsId);
    fn set_es(&mut self, id: RealEsId) -> VlcResult<()>;
    fn set_es_fmt(&mut self, id: RealEsId, fmt: &EsFormat) -> VlcResult<()>;
    fn set_es_state(&mut self, id: RealEsId, enabled: bool) -> VlcResult<()>;
    fn get_es_state(&self, id: RealEsId) -> VlcResult<bool>;
    fn set_group_meta(&mut self, group: i32, meta: &VlcMeta) -> VlcResult<()>;
}

/// In-memory `RealEsOut` implementation useful for testing and standalone pipelines.
#[derive(Debug, Default)]
pub struct MemoryRealEsOut {
    next_id: u64,
    pub streams: HashMap<RealEsId, (EsFormat, bool)>,
    pub sent_frames: Vec<(RealEsId, VlcFrame)>,
    pub group_meta: HashMap<i32, VlcMeta>,
    pub deleted_ids: Vec<RealEsId>,
}

impl MemoryRealEsOut {
    /// Creates an empty in-memory real ES output.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            ..Self::default()
        }
    }
}

impl RealEsOut for MemoryRealEsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId> {
        let id = RealEsId(self.next_id);
        self.next_id += 1;
        let selected = fmt.priority > ES_PRIORITY_NOT_DEFAULTABLE;
        self.streams.insert(id, (fmt.clone(), selected));
        Some(id)
    }

    fn send(&mut self, id: RealEsId, frame: VlcFrame) -> VlcResult<()> {
        if self.streams.contains_key(&id) {
            self.sent_frames.push((id, frame));
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("real es {id:?}")))
        }
    }

    fn del(&mut self, id: RealEsId) {
        self.streams.remove(&id);
        self.deleted_ids.push(id);
    }

    fn set_es(&mut self, id: RealEsId) -> VlcResult<()> {
        if let Some((_, selected)) = self.streams.get_mut(&id) {
            *selected = true;
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("real es {id:?}")))
        }
    }

    fn set_es_fmt(&mut self, id: RealEsId, fmt: &EsFormat) -> VlcResult<()> {
        if let Some((stored_fmt, _)) = self.streams.get_mut(&id) {
            *stored_fmt = fmt.clone();
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("real es {id:?}")))
        }
    }

    fn set_es_state(&mut self, id: RealEsId, enabled: bool) -> VlcResult<()> {
        if let Some((_, selected)) = self.streams.get_mut(&id) {
            *selected = enabled;
            Ok(())
        } else {
            Err(VlcError::NotFound(format!("real es {id:?}")))
        }
    }

    fn get_es_state(&self, id: RealEsId) -> VlcResult<bool> {
        self.streams
            .get(&id)
            .map(|(_, selected)| *selected)
            .ok_or_else(|| VlcError::NotFound(format!("real es {id:?}")))
    }

    fn set_group_meta(&mut self, group: i32, meta: &VlcMeta) -> VlcResult<()> {
        self.group_meta.insert(group, meta.clone());
        Ok(())
    }
}

/// PCR trustworthiness evaluation state matching `FakeESOut::PcrStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PcrStatus {
    WaitingFirst,
    Evaluating,
    #[default]
    Valid,
    Broken,
}

/// Timestamp mapping state for `associated` and `expected` fields in `FakeESOut`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimestampMapping {
    pub timestamp: VlcTick,
    pub timestamp_set: bool,
    pub offset_calculated: bool,
}

/// Control queries handled by `FakeESOut::esOutControl`.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutControlQuery {
    SetPcr(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    SetGroupMeta { group: i32, meta: VlcMeta },
    GetEsState { es_id: u64 },
    SetEs(u64),
    SetEsDefault(u64),
    SetEsState { es_id: u64, state: bool },
}

/// Result returned from `AbstractFakeEsOut::es_out_control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EsOutControlResult {
    Ack,
    EsState(bool),
}

/// Abstract fake ES output interface matching `adaptive::AbstractFakeEsOut`.
pub trait AbstractFakeEsOut {
    fn milestone_reached(&mut self);
    fn recycle(&mut self, id: u64);
    fn create_or_recycle_real_es_id(&mut self, id: u64);
    fn set_priority(&mut self, priority: i32);
    fn send_data(&mut self, id: u64, frame: VlcFrame);
    fn send_meta(&mut self, group: i32, meta: &VlcMeta);

    fn es_out_add(&mut self, fmt: &EsFormat) -> Option<u64>;
    fn es_out_send(&mut self, es_id: u64, frame: VlcFrame) -> VlcResult<()>;
    fn es_out_del(&mut self, es_id: u64);
    fn es_out_control(&mut self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult>;
    fn es_out_destroy(&mut self);
}

/// Unlocked state machine of `FakeESOut` (accessed directly or through [`LockedFakeEsOut`]).
pub struct FakeEsOutState {
    real_es_out: Box<dyn RealEsOut>,
    extra_info: Option<Box<dyn ExtraFmtInfoInterface>>,
    commands_queue: Box<dyn AbstractCommandsQueue>,
    commands_factory: Box<dyn CommandsFactory>,
    associated: TimestampMapping,
    expected: TimestampMapping,
    timestamps_offset: VlcTick,
    priority: i32,
    in_commands_group: bool,
    pcr_status: PcrStatus,
    pcr_comparison: VlcTick,
    next_fake_id: u64,
    fake_es_id_list: Vec<FakeEsOutId>,
    recycle_candidates: Vec<FakeEsOutId>,
    declared: Vec<FakeEsOutId>,
    start_times: SegmentTimes,
    synchronization_reference: SynchronizationReference,
    src_id: SrcId,
}

impl FakeEsOutState {
    /// Creates a new `FakeEsOutState` with the given real output, command queue, and command factory.
    pub fn new(
        real_es_out: Box<dyn RealEsOut>,
        commands_queue: Box<dyn AbstractCommandsQueue>,
        commands_factory: Box<dyn CommandsFactory>,
    ) -> Self {
        Self {
            real_es_out,
            extra_info: None,
            commands_queue,
            commands_factory,
            associated: TimestampMapping::default(),
            expected: TimestampMapping::default(),
            timestamps_offset: 0,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            in_commands_group: false,
            pcr_status: PcrStatus::Valid,
            pcr_comparison: VLC_TICK_INVALID,
            next_fake_id: 1,
            fake_es_id_list: Vec::new(),
            recycle_candidates: Vec::new(),
            declared: Vec::new(),
            start_times: SegmentTimes::default(),
            synchronization_reference: SynchronizationReference::default(),
            src_id: SrcId::dummy(),
        }
    }

    /// Returns a mutable reference to the underlying commands queue.
    pub fn commands_queue_mut(&mut self) -> &mut dyn AbstractCommandsQueue {
        self.commands_queue.as_mut()
    }

    /// Returns a shared reference to the underlying commands queue.
    pub fn commands_queue(&self) -> &dyn AbstractCommandsQueue {
        self.commands_queue.as_ref()
    }

    /// Returns a shared reference to the command factory.
    pub fn commands_factory(&self) -> &dyn CommandsFactory {
        self.commands_factory.as_ref()
    }

    /// Returns a shared reference to the downstream `RealEsOut`.
    pub fn real_es_out(&self) -> &dyn RealEsOut {
        self.real_es_out.as_ref()
    }

    /// Returns a mutable reference to the downstream `RealEsOut`.
    pub fn real_es_out_mut(&mut self) -> &mut dyn RealEsOut {
        self.real_es_out.as_mut()
    }

    /// Returns the current PCR validation status.
    pub const fn pcr_status(&self) -> PcrStatus {
        self.pcr_status
    }

    /// Sets or clears the associated timestamp used for ID3/header remapping.
    pub fn set_associated_timestamp(&mut self, ts: VlcTick) {
        if ts == VLC_TICK_INVALID {
            self.associated.timestamp_set = false;
            self.timestamps_offset = 0;
        } else if !self.associated.timestamp_set {
            self.associated.timestamp_set = true;
            self.associated.timestamp = ts;
            self.associated.offset_calculated = false;
        }
    }

    /// Sets an explicit `(mpegts, muxed)` timestamp association, immediately computing `timestamps_offset`.
    pub fn set_associated_timestamp_mapped(&mut self, mpegts: VlcTick, muxed: VlcTick) {
        if mpegts == VLC_TICK_INVALID {
            self.set_associated_timestamp(mpegts);
        } else {
            self.associated.timestamp_set = true;
            self.associated.offset_calculated = true;
            self.timestamps_offset = mpegts.saturating_sub(muxed);
        }
    }

    /// Sets or clears the expected playlist timestamp for zero-based segment formats.
    pub fn set_expected_timestamp(&mut self, ts: VlcTick) {
        if ts == VLC_TICK_INVALID {
            self.expected.timestamp_set = false;
            self.timestamps_offset = 0;
        } else if !self.expected.timestamp_set {
            self.expected.timestamp_set = true;
            self.expected.timestamp = ts;
            self.expected.offset_calculated = false;
        }
    }

    /// Resets expected/associated timestamps and segment start times.
    pub fn reset_timestamps(&mut self) {
        self.set_expected_timestamp(VLC_TICK_INVALID);
        self.set_associated_timestamp(VLC_TICK_INVALID);
        self.start_times = SegmentTimes::default();
    }

    /// Returns the number of declared or active real elementary streams.
    pub fn es_count(&self) -> usize {
        if !self.declared.is_empty() {
            return self.declared.len();
        }
        self.fake_es_id_list
            .iter()
            .filter(|id| id.real_es_id().is_some())
            .count()
    }

    /// Returns `true` if any declared or active ES is selected in the real output.
    pub fn has_selected_es(&self) -> bool {
        self.declared
            .iter()
            .chain(self.fake_es_id_list.iter())
            .any(|id| self.has_selected_es_id(id))
    }

    /// Returns `true` if the specified `FakeEsOutId` is bound and currently selected.
    pub fn has_selected_es_id(&self, id: &dyn AbstractFakeEsOutId) -> bool {
        match id.real_es_id() {
            Some(real_id) => self.real_es_out.get_es_state(real_id).unwrap_or(false),
            None => false,
        }
    }

    /// Returns `true` when there are pending ES entries waiting for recycling/GC.
    pub fn restarting(&self) -> bool {
        !self.recycle_candidates.is_empty()
    }

    /// Installs or clears the optional extra format metadata provider.
    pub fn set_extra_info_provider(&mut self, extra: Option<Box<dyn ExtraFmtInfoInterface>>) {
        self.extra_info = extra;
    }

    /// Remaps `ts` using `associated` or `expected` timestamp offsets.
    pub fn fix_timestamp(&mut self, mut ts: VlcTick) -> VlcTick {
        if ts != VLC_TICK_INVALID {
            if self.associated.timestamp_set {
                if !self.associated.offset_calculated {
                    self.timestamps_offset = self.associated.timestamp.saturating_sub(ts);
                    self.associated.offset_calculated = true;
                }
            } else if self.expected.timestamp_set && !self.expected.offset_calculated {
                if ts < vlc_tick_from_sec(1) {
                    self.timestamps_offset = self.expected.timestamp.saturating_sub(ts);
                } else {
                    self.timestamps_offset = 0;
                }
                self.expected.offset_calculated = true;
            }
            ts = ts.saturating_add(self.timestamps_offset);
        }
        ts
    }

    /// Unwraps 33-bit MPEG-TS rollovers and maps `ts` onto the continuous synchronization timeline.
    pub fn apply_timestamp_continuity(&mut self, mut ts: VlcTick) -> VlcTick {
        if ts == VLC_TICK_INVALID {
            return ts;
        }

        if self.synchronization_reference.times.segment.demux != VLC_TICK_INVALID {
            let ref_demux = self.synchronization_reference.times.segment.demux;
            while (ts as i128 - ref_demux as i128) > MPEG_TS_HALF_ROLLOVER as i128 {
                ts = ts.saturating_sub(MPEG_TS_ROLLOVER);
            }
            while (ref_demux as i128 - ts as i128) > MPEG_TS_HALF_ROLLOVER as i128 {
                ts = ts.saturating_add(MPEG_TS_ROLLOVER);
            }
        }

        if self.synchronization_reference.times.segment.demux != VLC_TICK_INVALID
            && self.synchronization_reference.times.continuous != VLC_TICK_INVALID
        {
            let ref_demux = self.synchronization_reference.times.segment.demux;
            let continuity_offset = self
                .synchronization_reference
                .times
                .continuous
                .saturating_sub(ref_demux);

            // Avoid triggering a false roll when reference is ~13 hours behind.
            if (ts as i128 - ref_demux as i128) > (MPEG_TS_HALF_ROLLOVER / 2) as i128 {
                self.synchronization_reference
                    .times
                    .offset_by(MPEG_TS_HALF_ROLLOVER / 2);
            }

            ts = ts.saturating_add(continuity_offset);
        } else {
            self.synchronization_reference.times.segment = self.start_times;
            self.synchronization_reference.times.segment.demux = ts;
            self.synchronization_reference.times.continuous = ts;
        }

        ts
    }

    /// Pre-declares an elementary stream before segment data flows.
    pub fn declare_es(&mut self, fmt: &EsFormat) {
        if !self.recycle_candidates.is_empty() || !self.fake_es_id_list.is_empty() {
            return;
        }

        let mut fake_id = self.create_new_id(fmt);
        if let Some(real_id) = self.real_es_out.add(fake_id.fmt()) {
            fake_id.set_real_es_id(Some(real_id));
            self.declared.insert(0, fake_id);
        }
    }

    /// Schedules a milestone command if a command group (`add`/`del`) is currently open.
    pub fn schedule_necessary_milestone(&mut self) {
        if self.in_commands_group {
            if let Some(cmd) = self.commands_factory.create_es_out_milestone_command() {
                self.commands_queue.schedule(cmd);
            }
            self.in_commands_group = false;
        }
    }

    /// Returns `true` if segment media start time has been configured.
    pub const fn has_segment_start_times(&self) -> bool {
        self.start_times.media != VLC_TICK_INVALID
    }

    /// Sets the segment start times for new synchronization anchors.
    pub fn set_segment_start_times(&mut self, times: SegmentTimes) {
        self.start_times = times;
    }

    /// Schedules a media progress notification command.
    pub fn set_segment_progress_times(&mut self, times: SegmentTimes) {
        if let Some(cmd) = self
            .commands_factory
            .create_es_out_media_progress_command(times)
        {
            self.commands_queue.schedule(cmd);
        }
    }

    /// Returns `true` if a continuous synchronization reference is active.
    pub const fn has_synchronization_reference(&self) -> bool {
        self.synchronization_reference.times.continuous != VLC_TICK_INVALID
    }

    /// Installs the active synchronization reference.
    pub fn set_synchronization_reference(&mut self, reference: SynchronizationReference) {
        self.synchronization_reference = reference;
    }

    /// Returns the active synchronization reference.
    pub const fn synchronization_reference(&self) -> SynchronizationReference {
        self.synchronization_reference
    }

    /// Sets the `SrcId` assigned to newly created `FakeEsOutId` instances.
    pub fn set_src_id(&mut self, src_id: SrcId) {
        self.src_id = src_id;
    }

    /// Configures whether downstream PCR values are initially trusted or must be evaluated.
    pub fn set_pcr_trusted(&mut self, trusted: bool) {
        self.pcr_status = if trusted {
            PcrStatus::Valid
        } else {
            PcrStatus::WaitingFirst
        };
        self.pcr_comparison = VLC_TICK_INVALID;
    }

    /// Schedules a PCR reset control command.
    pub fn schedule_pcr_reset(&mut self) {
        if let Some(cmd) = self
            .commands_factory
            .create_es_out_control_reset_pcr_command()
        {
            self.commands_queue.schedule(cmd);
        }
    }

    /// Queues `Del` commands for all active ES IDs not yet scheduled for deletion.
    pub fn schedule_all_for_deletion(&mut self) {
        for es_id in &mut self.fake_es_id_list {
            if !es_id.scheduled_for_deletion() {
                if let Some(cmd) = self.commands_factory.create_es_out_del_command(es_id.id) {
                    self.commands_queue.schedule(cmd);
                    es_id.set_scheduled_for_deletion();
                }
            }
        }
    }

    /// Cancels all queued commands and moves all active ES IDs to `recycle_candidates`.
    pub fn recycle_all(&mut self) {
        self.commands_queue.abort(true);
        self.recycle_candidates
            .append(&mut self.fake_es_id_list);
    }

    /// Releases and deletes any unused `declared` and `recycle_candidates` real ES streams.
    pub fn gc(&mut self) {
        if !self.declared.is_empty() {
            let declared = std::mem::take(&mut self.declared);
            self.recycle_candidates.splice(0..0, declared);
        }

        if self.recycle_candidates.is_empty() {
            return;
        }

        for cand in self.recycle_candidates.drain(..) {
            if let Some(real_id) = cand.real_es_id() {
                let _ = self.real_es_out.set_es_state(real_id, false);
                self.real_es_out.del(real_id);
            }
        }
    }

    fn create_new_id(&mut self, fmt: &EsFormat) -> FakeEsOutId {
        let mut fmt_copy = fmt.clone();
        fmt_copy.group = 0; // Always ignore group for adaptive
        fmt_copy.id = -1;
        fmt_copy.priority = self.priority;

        if let Some(extra) = &self.extra_info {
            extra.fill_extra_fmt_info(&mut fmt_copy);
        }

        let id = self.next_fake_id;
        self.next_fake_id += 1;
        FakeEsOutId::with_src_id(id, fmt_copy, self.src_id)
    }
}

impl Drop for FakeEsOutState {
    fn drop(&mut self) {
        self.recycle_all();
        self.gc();
    }
}

impl AbstractFakeEsOut for FakeEsOutState {
    fn milestone_reached(&mut self) {
        self.gc();
    }

    fn recycle(&mut self, id: u64) {
        if let Some(pos) = self.fake_es_id_list.iter().position(|e| e.id == id) {
            let entry = self.fake_es_id_list.remove(pos);
            self.recycle_candidates.push(entry);
        }
    }

    fn create_or_recycle_real_es_id(&mut self, id: u64) {
        if !self.declared.is_empty() {
            let declared = std::mem::take(&mut self.declared);
            self.recycle_candidates.splice(0..0, declared);
        }

        let Some(target_idx) = self.fake_es_id_list.iter().position(|e| e.id == id) else {
            return;
        };
        let target_snapshot = self.fake_es_id_list[target_idx].clone();

        let replace_es = true;
        let mut preexisting = false;
        let mut select = false;
        let mut real_id: Option<RealEsId> = None;
        let mut matched_cand_idx: Option<usize> = None;

        for (idx, cand) in self.recycle_candidates.iter().enumerate() {
            if cand.is_compatible(&target_snapshot) {
                real_id = cand.real_es_id();
                matched_cand_idx = Some(idx);
                break;
            } else if cand.fmt().category == target_snapshot.fmt().category
                && cand.real_es_id().is_some()
            {
                if replace_es {
                    preexisting = true;
                    if !select {
                        select = self.has_selected_es_id(cand);
                    }
                } else {
                    if let Some(rid) = cand.real_es_id() {
                        let _ = self.real_es_out.set_es_fmt(rid, target_snapshot.fmt());
                        real_id = Some(rid);
                    }
                    matched_cand_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = matched_cand_idx {
            let mut removed = self.recycle_candidates.remove(idx);
            removed.set_real_es_id(None);
        }

        if real_id.is_none() {
            let mut fmt = target_snapshot.fmt().clone();
            fmt.priority = if preexisting && !select {
                ES_PRIORITY_NOT_DEFAULTABLE
            } else {
                self.priority
            };
            real_id = self.real_es_out.add(&fmt);
            if let Some(rid) = real_id {
                if preexisting && select {
                    let _ = self.real_es_out.set_es(rid);
                }
            }
        }

        if let Some(entry) = self.fake_es_id_list.get_mut(target_idx) {
            entry.set_real_es_id(real_id);
        }
    }

    fn set_priority(&mut self, priority: i32) {
        self.priority = priority;
    }

    fn send_data(&mut self, id: u64, frame: VlcFrame) {
        self.gc();
        let real_id = self
            .fake_es_id_list
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.real_es_id());
        if let Some(rid) = real_id {
            let _ = self.real_es_out.send(rid, frame);
        }
        self.gc();
    }

    fn send_meta(&mut self, group: i32, meta: &VlcMeta) {
        let _ = self.real_es_out.set_group_meta(group, meta);
    }

    fn es_out_add(&mut self, fmt: &EsFormat) -> Option<u64> {
        if !matches!(
            fmt.category,
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu
        ) {
            return None;
        }

        let es_id = self.create_new_id(fmt);
        let raw_id = es_id.id;
        if let Some(cmd) = self.commands_factory.create_es_out_add_command(raw_id) {
            self.fake_es_id_list.push(es_id);
            self.commands_queue.schedule(cmd);
            self.in_commands_group = true;
            Some(raw_id)
        } else {
            None
        }
    }

    fn es_out_send(&mut self, es_id: u64, mut frame: VlcFrame) -> VlcResult<()> {
        self.schedule_necessary_milestone();

        let Some(entry) = self.fake_es_id_list.iter().find(|e| e.id == es_id) else {
            return Err(VlcError::NotFound(format!("fake es {es_id}")));
        };
        if entry.scheduled_for_deletion() {
            return Err(VlcError::InvalidArg(format!(
                "fake es {es_id} is scheduled for deletion"
            )));
        }

        frame.dts = self.fix_timestamp(frame.dts);
        frame.pts = self.fix_timestamp(frame.pts);

        if !self.has_synchronization_reference() && frame.dts != VLC_TICK_INVALID {
            self.synchronization_reference.times.segment = self.start_times;
            self.synchronization_reference.times.continuous = frame.dts;
            self.synchronization_reference.times.segment.demux = frame.dts;
        }

        frame.dts = self.apply_timestamp_continuity(frame.dts);
        frame.pts = self.apply_timestamp_continuity(frame.pts);

        let mut times = SegmentTimes::default();
        if frame.dts != VLC_TICK_INVALID {
            times = self.synchronization_reference.times.segment;
            times.offset_by(frame.dts.saturating_sub(times.demux));
            self.pcr_comparison = frame.dts;
        }

        if let Some(cmd) = self
            .commands_factory
            .create_es_out_send_command(es_id, times, frame)
        {
            self.commands_queue.schedule(cmd);
            Ok(())
        } else {
            Err(VlcError::Generic(
                "failed to create EsOutSend command".to_string(),
            ))
        }
    }

    fn es_out_del(&mut self, es_id: u64) {
        if let Some(cmd) = self.commands_factory.create_es_out_del_command(es_id) {
            if let Some(entry) = self.fake_es_id_list.iter_mut().find(|e| e.id == es_id) {
                entry.set_scheduled_for_deletion();
            }
            self.commands_queue.schedule(cmd);
        }
        self.in_commands_group = true;
    }

    fn es_out_control(&mut self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult> {
        self.schedule_necessary_milestone();

        match query {
            EsOutControlQuery::SetPcr(pcr) => {
                self.handle_pcr_control(0, pcr)?;
                Ok(EsOutControlResult::Ack)
            }
            EsOutControlQuery::SetGroupPcr { group, pcr } => {
                self.handle_pcr_control(group, pcr)?;
                Ok(EsOutControlResult::Ack)
            }
            EsOutControlQuery::SetGroupMeta { meta, .. } => {
                if let Some(cmd) = self.commands_factory.create_es_out_meta_command(-1, meta) {
                    self.commands_queue.schedule(cmd);
                    Ok(EsOutControlResult::Ack)
                } else {
                    Err(VlcError::Generic(
                        "failed to create EsOutMeta command".to_string(),
                    ))
                }
            }
            EsOutControlQuery::GetEsState { .. } => Ok(EsOutControlResult::EsState(true)),
            EsOutControlQuery::SetEs(_)
            | EsOutControlQuery::SetEsDefault(_)
            | EsOutControlQuery::SetEsState { .. } => Ok(EsOutControlResult::Ack),
        }
    }

    fn es_out_destroy(&mut self) {
        self.schedule_necessary_milestone();
        if let Some(cmd) = self.commands_factory.create_es_out_destroy_command() {
            self.commands_queue.schedule(cmd);
        }
    }
}

impl FakeEsOutState {
    fn handle_pcr_control(&mut self, group: i32, mut pcr: VlcTick) -> VlcResult<()> {
        let mut times = SegmentTimes::default();

        if self.pcr_status != PcrStatus::WaitingFirst
            && self.synchronization_reference.times.segment.demux != VLC_TICK_INVALID
        {
            pcr = self.fix_timestamp(pcr);
            pcr = self.apply_timestamp_continuity(pcr);
            times = self.synchronization_reference.times.segment;
            times.offset_by(pcr.saturating_sub(times.demux));
        } else {
            pcr = VLC_TICK_INVALID;
        }

        if self.pcr_status == PcrStatus::WaitingFirst {
            self.pcr_status = PcrStatus::Evaluating;
        } else if self.pcr_status == PcrStatus::Evaluating
            && self.pcr_comparison != VLC_TICK_INVALID
            && pcr != VLC_TICK_INVALID
        {
            if pcr.saturating_sub(self.pcr_comparison).abs() > PCR_EVALUATION_THRESHOLD {
                self.pcr_status = PcrStatus::Broken;
            } else {
                self.pcr_status = PcrStatus::Valid;
            }
        }

        if self.pcr_status == PcrStatus::Broken {
            times = SegmentTimes::default();
            pcr = VLC_TICK_INVALID;
        }

        if let Some(cmd) = self
            .commands_factory
            .create_es_out_control_pcr_command(group, times, pcr)
        {
            self.commands_queue.schedule(cmd);
            Ok(())
        } else {
            Err(VlcError::Generic(
                "failed to create EsOutControlPCR command".to_string(),
            ))
        }
    }
}

/// RAII mutex guard matching `FakeESOut::LockedFakeEsOut`.
pub struct LockedFakeEsOut<'a> {
    guard: MutexGuard<'a, FakeEsOutState>,
}

impl<'a> Deref for LockedFakeEsOut<'a> {
    type Target = FakeEsOutState;

    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}

impl<'a> DerefMut for LockedFakeEsOut<'a> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}

/// Thread-safe fake elementary stream output matching `adaptive::FakeESOut`.
pub struct FakeEsOut {
    inner: Mutex<FakeEsOutState>,
}

impl FakeEsOut {
    /// Creates a new `FakeEsOut` wrapping `real_es_out`, `commands_queue`, and `commands_factory`.
    pub fn new(
        real_es_out: Box<dyn RealEsOut>,
        commands_queue: Box<dyn AbstractCommandsQueue>,
        commands_factory: Box<dyn CommandsFactory>,
    ) -> Self {
        Self {
            inner: Mutex::new(FakeEsOutState::new(
                real_es_out,
                commands_queue,
                commands_factory,
            )),
        }
    }

    /// Acquires the internal mutex and returns a `LockedFakeEsOut` RAII guard.
    pub fn with_lock(&self) -> VlcResult<LockedFakeEsOut<'_>> {
        self.inner
            .lock()
            .map(|guard| LockedFakeEsOut { guard })
            .map_err(|_| VlcError::Generic("FakeEsOut mutex poisoned".to_string()))
    }

    /// Locks and adds a slave elementary stream, returning its fake ES ID on success.
    pub fn es_out_add(&self, fmt: &EsFormat) -> Option<u64> {
        self.with_lock().ok()?.es_out_add(fmt)
    }

    /// Locks and forwards a demuxed frame into the adaptive command queue.
    pub fn es_out_send(&self, es_id: u64, frame: VlcFrame) -> VlcResult<()> {
        self.with_lock()?.es_out_send(es_id, frame)
    }

    /// Locks and schedules deletion of the specified fake ES ID.
    pub fn es_out_del(&self, es_id: u64) -> VlcResult<()> {
        self.with_lock()?.es_out_del(es_id);
        Ok(())
    }

    /// Locks and executes an `es_out_Control` query.
    pub fn es_out_control(&self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult> {
        self.with_lock()?.es_out_control(query)
    }

    /// Locks and schedules an `EsOutDestroy` command.
    pub fn es_out_destroy(&self) -> VlcResult<()> {
        self.with_lock()?.es_out_destroy();
        Ok(())
    }
}

impl AbstractFakeEsOut for FakeEsOut {
    fn milestone_reached(&mut self) {
        if let Ok(mut guard) = self.with_lock() {
            guard.milestone_reached();
        }
    }

    fn recycle(&mut self, id: u64) {
        if let Ok(mut guard) = self.with_lock() {
            guard.recycle(id);
        }
    }

    fn create_or_recycle_real_es_id(&mut self, id: u64) {
        if let Ok(mut guard) = self.with_lock() {
            guard.create_or_recycle_real_es_id(id);
        }
    }

    fn set_priority(&mut self, priority: i32) {
        if let Ok(mut guard) = self.with_lock() {
            guard.set_priority(priority);
        }
    }

    fn send_data(&mut self, id: u64, frame: VlcFrame) {
        if let Ok(mut guard) = self.with_lock() {
            guard.send_data(id, frame);
        }
    }

    fn send_meta(&mut self, group: i32, meta: &VlcMeta) {
        if let Ok(mut guard) = self.with_lock() {
            guard.send_meta(group, meta);
        }
    }

    fn es_out_add(&mut self, fmt: &EsFormat) -> Option<u64> {
        FakeEsOut::es_out_add(self, fmt)
    }

    fn es_out_send(&mut self, es_id: u64, frame: VlcFrame) -> VlcResult<()> {
        FakeEsOut::es_out_send(self, es_id, frame)
    }

    fn es_out_del(&mut self, es_id: u64) {
        let _ = FakeEsOut::es_out_del(self, es_id);
    }

    fn es_out_control(&mut self, query: EsOutControlQuery) -> VlcResult<EsOutControlResult> {
        FakeEsOut::es_out_control(self, query)
    }

    fn es_out_destroy(&mut self) {
        let _ = FakeEsOut::es_out_destroy(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_test_fake_es_out() -> FakeEsOut {
        FakeEsOut::new(
            Box::new(MemoryRealEsOut::new()),
            Box::new(VecCommandsQueue::new()),
            Box::new(DefaultCommandsFactory),
        )
    }

    #[test]
    fn fix_timestamp_associated_and_expected_offsets() {
        let out = make_test_fake_es_out();
        let mut guard = out.with_lock().expect("lock succeeds");

        // Associated timestamp maps the first valid tick to the target value.
        guard.set_associated_timestamp(vlc_tick_from_sec(100));
        assert_eq!(guard.fix_timestamp(vlc_tick_from_sec(10)), vlc_tick_from_sec(100));
        assert_eq!(guard.fix_timestamp(vlc_tick_from_sec(12)), vlc_tick_from_sec(102));
        assert_eq!(guard.fix_timestamp(VLC_TICK_INVALID), VLC_TICK_INVALID);

        // Resetting clears both associated/expected mappings and offset.
        guard.reset_timestamps();
        guard.set_expected_timestamp(vlc_tick_from_sec(50));
        // Input < 1s starts at 0 and gets shifted to expected.
        assert_eq!(guard.fix_timestamp(vlc_tick_from_ms(200)), vlc_tick_from_sec(50));
        assert_eq!(guard.fix_timestamp(vlc_tick_from_ms(700)), vlc_tick_from_ms(50_500));
    }

    #[test]
    fn apply_timestamp_continuity_unwraps_33bit_rollover() {
        let out = make_test_fake_es_out();
        let mut guard = out.with_lock().expect("lock succeeds");
        guard.set_segment_start_times(SegmentTimes::new(VLC_TICK_0, vlc_tick_from_sec(10), VLC_TICK_INVALID));

        let near_wrap = MPEG_TS_ROLLOVER - vlc_tick_from_sec(1);
        let first = guard.apply_timestamp_continuity(near_wrap);
        assert_eq!(first, near_wrap);
        assert!(guard.has_synchronization_reference());

        // Wrapped back near zero should unwrap forward by MPEG_TS_ROLLOVER.
        let wrapped = vlc_tick_from_sec(2);
        let continuous = guard.apply_timestamp_continuity(wrapped);
        assert_eq!(continuous, MPEG_TS_ROLLOVER + vlc_tick_from_sec(2));
    }

    #[test]
    fn pcr_status_transitions_from_untrusted_to_valid_or_broken() {
        let out = make_test_fake_es_out();
        let video_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let es_id = out.es_out_add(&video_fmt).expect("video ES accepted");

        {
            let mut guard = out.with_lock().expect("lock succeeds");
            guard.set_pcr_trusted(false);
            assert_eq!(guard.pcr_status(), PcrStatus::WaitingFirst);

            let mut frame = VlcFrame::new(vec![1, 2, 3]);
            frame.dts = vlc_tick_from_sec(10);
            frame.pts = vlc_tick_from_sec(10);
            guard.es_out_send(es_id, frame).expect("send succeeds");

            // First PCR moves WaitingFirst -> Evaluating and suppresses PCR value.
            guard
                .es_out_control(EsOutControlQuery::SetPcr(vlc_tick_from_sec(10)))
                .expect("first pcr");
            assert_eq!(guard.pcr_status(), PcrStatus::Evaluating);

            // Second PCR within 2s threshold moves Evaluating -> Valid.
            guard
                .es_out_control(EsOutControlQuery::SetPcr(vlc_tick_from_sec(11)))
                .expect("second pcr");
            assert_eq!(guard.pcr_status(), PcrStatus::Valid);

            // Reset untrusted and provide a wildly diverging PCR (>2s) -> Broken.
            guard.set_pcr_trusted(false);
            let mut frame2 = VlcFrame::new(vec![4, 5, 6]);
            frame2.dts = vlc_tick_from_sec(10);
            frame2.pts = vlc_tick_from_sec(10);
            guard.es_out_send(es_id, frame2).expect("send succeeds");
            guard
                .es_out_control(EsOutControlQuery::SetPcr(vlc_tick_from_sec(10)))
                .expect("first pcr");
            guard
                .es_out_control(EsOutControlQuery::SetPcr(vlc_tick_from_sec(20)))
                .expect("broken pcr");
            assert_eq!(guard.pcr_status(), PcrStatus::Broken);
        }
    }

    #[test]
    fn declare_es_recycle_and_gc_lifecycle() {
        let out = make_test_fake_es_out();
        let mut guard = out.with_lock().expect("lock succeeds");

        let audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        guard.declare_es(&audio_fmt);
        assert_eq!(guard.es_count(), 1);
        assert!(guard.has_selected_es());

        // Non-media category (Data) is rejected by es_out_add.
        let data_fmt = EsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"priv"));
        assert!(guard.es_out_add(&data_fmt).is_none());

        // Adding compatible audio ES and recycling reuses the declared real ES ID.
        let fake_audio = guard.es_out_add(&audio_fmt).expect("audio ES accepted");
        guard.create_or_recycle_real_es_id(fake_audio);
        assert!(!guard.restarting());
        assert_eq!(guard.es_count(), 1);

        // Recycle and garbage collect removes the real ES.
        guard.recycle(fake_audio);
        assert!(guard.restarting());
        guard.milestone_reached();
        assert!(!guard.restarting());
        assert_eq!(guard.es_count(), 0);
    }

    #[test]
    fn mapped_timestamp_deletion_and_recycle_all() {
        let out = make_test_fake_es_out();
        let src = SrcId::make();
        assert!(!src.is_dummy());

        let mut guard = out.with_lock().expect("lock succeeds");
        guard.set_src_id(src);
        guard.set_associated_timestamp_mapped(vlc_tick_from_sec(200), vlc_tick_from_sec(50));
        assert_eq!(guard.fix_timestamp(vlc_tick_from_sec(55)), vlc_tick_from_sec(205));

        let spu_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let spu_id = guard.es_out_add(&spu_fmt).expect("SPU ES accepted");
        guard.schedule_pcr_reset();
        guard.schedule_all_for_deletion();

        // Double-send after scheduled for deletion must error.
        let err = guard.es_out_send(spu_id, VlcFrame::new(vec![0xAA]));
        assert!(err.is_err());

        let mut meta = VlcMeta::new();
        meta.set("title", "Adaptive Track");
        guard.send_meta(0, &meta);

        guard.recycle_all();
        assert!(guard.commands_queue().is_empty());
        assert!(guard.restarting());
        guard.gc();
        assert!(!guard.restarting());
    }
}
