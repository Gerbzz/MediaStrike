//! Pure-Rust port of VLC's adaptive streaming `FakeESOut` multiplexer bridge.
//!
//! Upstream source: `videolan/vlc` — `modules/demux/adaptive/plumbing/FakeESOut.cpp`
//! (with matching interfaces from `FakeESOut.hpp`, `FakeESOutID.hpp`, `CommandsQueue.hpp`,
//! `Time.hpp`, and `ID.hpp`).
//!
//! # License / Provenance
//! Copyright (C) 2014-2015 VideoLAN and VLC Authors.
//! Ported under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).

use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Minimum priority for selectable elementary streams (`ES_PRIORITY_SELECTABLE_MIN`).
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;
/// Priority for streams that can be selected manually but not as default (`ES_PRIORITY_NOT_DEFAULTABLE`).
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
/// Priority for non-selectable elementary streams (`ES_PRIORITY_NOT_SELECTABLE`).
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -2;
/// Minimum ES priority value (`ES_PRIORITY_MIN`).
pub const ES_PRIORITY_MIN: i32 = ES_PRIORITY_NOT_SELECTABLE;

/// 33-bit MPEG-TS PCR/PTS rollover interval converted to microsecond `VlcTick`
/// (`INT64_C(0x1FFFFFFFF) * 100 / 9`).
pub const MPEG_TS_ROLLOVER: VlcTick = 0x1_FFFF_FFFF_i64 * 100 / 9;
/// Half of the 33-bit MPEG-TS rollover interval (`INT64_C(0x0FFFFFFFF) * 100 / 9`).
pub const MPEG_TS_HALF_ROLLOVER: VlcTick = 0x0_FFFF_FFFF_i64 * 100 / 9;

/// Opaque handle representing a real downstream `es_out_id_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RealEsId(pub u64);

/// Opaque handle representing a `FakeESOutID *` exposed as `es_out_id_t *` to slave demuxers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct FakeEsIdKey(pub u64);

static NEXT_FAKE_ES_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(1);

/// Elementary stream type classification used by the adaptive command queue (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

/// Source stream identifier (`adaptive::SrcID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SrcId {
    id: u32,
}

impl SrcId {
    /// Allocates a new unique `SrcId` (`SrcID::make()`).
    pub fn make() -> Self {
        let id = NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed);
        Self { id }
    }

    /// Returns the dummy sentinel `SrcId` (`SrcID::dummy()`).
    pub const fn dummy() -> Self {
        Self { id: 0 }
    }

    /// Returns the raw numeric identifier.
    pub const fn raw(self) -> u32 {
        self.id
    }
}

impl Default for SrcId {
    fn default() -> Self {
        Self::dummy()
    }
}

/// Elementary stream format descriptor mirroring `es_format_t` fields used by `FakeESOut`.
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
    pub audio_rate: u32,
    pub audio_channels: u32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            group: 0,
            id: -1,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            profile: -1,
            level: -1,
            audio_rate: 0,
            audio_channels: 0,
            extra: Vec::new(),
            language: None,
            description: None,
        }
    }
}

impl EsFormat {
    /// Initializes a format descriptor (`es_format_Init`).
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }

    /// Checks structural format compatibility (`es_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match self.cat {
            EsCategory::Audio => {
                self.audio_rate == other.audio_rate && self.audio_channels == other.audio_channels
            }
            EsCategory::Video | EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => true,
        }
    }
}

/// Segment timestamps (`adaptive::SegmentTimes`).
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
    /// Constructs a `SegmentTimes` tuple.
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    /// Shifts all valid timestamp fields by `offset` (`SegmentTimes::offsetBy`).
    pub fn offset_by(&mut self, offset: VlcTick) {
        if offset == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux = self.demux.saturating_add(offset);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(offset);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(offset);
        }
    }
}

/// Combined continuous and segment timestamps (`adaptive::Times`).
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
    /// Constructs `Times` from segment times and a continuous timestamp.
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    /// Shifts `continuous` and `segment` by `offset` (`Times::offsetBy`).
    pub fn offset_by(&mut self, offset: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(offset);
        }
        self.segment.offset_by(offset);
    }
}

/// Sequence number and timing reference pair (`adaptive::SynchronizationReference`).
pub type SynchronizationReference = (u64, Times);

/// Control queries sent to the downstream real `es_out_t`.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutControl<'a> {
    SetEs(RealEsId),
    SetEsDefault(RealEsId),
    SetEsState { id: RealEsId, enabled: bool },
    GetEsState { id: RealEsId },
    SetEsFmt { id: RealEsId, fmt: &'a EsFormat },
    SetPcr(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    SetGroupMeta { group: i32, meta: &'a VlcMeta },
}

/// Control queries received by `FakeESOut` from slave demuxers (`es_out_Control`).
#[derive(Debug, Clone, PartialEq)]
pub enum FakeEsOutControl<'a> {
    SetPcr(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    SetGroupMeta { group: i32, meta: &'a VlcMeta },
    GetEsState(FakeEsIdKey),
    SetEs(FakeEsIdKey),
    SetEsDefault(FakeEsIdKey),
    SetEsState { id: FakeEsIdKey, enabled: bool },
    Other(i32),
}

/// Result returned by `FakeEsOutControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FakeEsOutControlResult {
    Ok,
    EsState(bool),
}

/// Downstream real ES output interface (`es_out_t`).
pub trait RealEsOut: Send {
    fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId>;
    fn send(&mut self, id: RealEsId, block: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: RealEsId);
    fn control(&mut self, query: EsOutControl<'_>) -> VlcResult<Option<bool>>;
}

/// Extra format metadata injector (`adaptive::ExtraFMTInfoInterface`).
pub trait ExtraFmtInfoInterface: Send + Sync {
    fn fill_extra_fmt_info(&self, fmt: &mut EsFormat);
}

/// Abstract fake ES ID interface (`adaptive::AbstractFakeESOutID`).
pub trait AbstractFakeEsOutId {
    fn key(&self) -> FakeEsIdKey;
    fn real_es_id(&self) -> Option<RealEsId>;
    fn es_type(&self) -> EsType;
}

/// Fake elementary stream identifier (`adaptive::FakeESOutID`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeEsOutId {
    key: FakeEsIdKey,
    real_es_id: Option<RealEsId>,
    fmt: EsFormat,
    pending_delete: bool,
    src_id: SrcId,
}

impl FakeEsOutId {
    /// Creates a new `FakeEsOutId` with a freshly generated `SrcId`.
    pub fn new(fmt: &EsFormat) -> Self {
        Self::with_src_id(fmt, SrcId::make())
    }

    /// Creates a new `FakeEsOutId` bound to an explicit `SrcId`.
    pub fn with_src_id(fmt: &EsFormat, src_id: SrcId) -> Self {
        let key = FakeEsIdKey(NEXT_FAKE_ES_ID.fetch_add(1, Ordering::Relaxed));
        Self {
            key,
            real_es_id: None,
            fmt: fmt.clone(),
            pending_delete: false,
            src_id,
        }
    }

    /// Sets the underlying real ES output ID (`FakeESOutID::setRealESID`).
    pub fn set_real_es_id(&mut self, real_es_id: Option<RealEsId>) {
        self.real_es_id = real_es_id;
    }

    /// Returns a reference to the ES format (`FakeESOutID::getFmt`).
    pub fn fmt(&self) -> &EsFormat {
        &self.fmt
    }

    /// Returns the source ID.
    pub fn src_id(&self) -> SrcId {
        self.src_id
    }

    /// Marks this ID as scheduled for deletion (`FakeESOutID::setScheduledForDeletion`).
    pub fn set_scheduled_for_deletion(&mut self) {
        self.pending_delete = true;
    }

    /// Returns true if a delete command has already been queued (`FakeESOutID::scheduledForDeletion`).
    pub fn scheduled_for_deletion(&self) -> bool {
        self.pending_delete
    }

    /// Checks whether another `FakeEsOutId` can be recycled into this ES (`FakeESOutID::isCompatible`).
    pub fn is_compatible(&self, other: &Self) -> bool {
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

        let h264 = VlcFourcc::from_bytes(*b"h264");
        let hevc = VlcFourcc::from_bytes(*b"hevc");
        let vc1 = VlcFourcc::from_bytes(*b"VC-1");
        let av1 = VlcFourcc::from_bytes(*b"av01");

        if self.fmt.codec == h264
            || self.fmt.codec == hevc
            || self.fmt.codec == vc1
            || self.fmt.codec == av1
        {
            return !self.fmt.extra.is_empty() && self.fmt.extra == other.fmt.extra;
        }

        if self.fmt.cat == EsCategory::Audio {
            if self.fmt.audio_rate != other.fmt.audio_rate {
                return false;
            }
            if !self.fmt.extra.is_empty() && self.fmt.extra != other.fmt.extra {
                return false;
            }
        }

        other.fmt.is_similar(&self.fmt)
    }
}

impl AbstractFakeEsOutId for FakeEsOutId {
    fn key(&self) -> FakeEsIdKey {
        self.key
    }

    fn real_es_id(&self) -> Option<RealEsId> {
        self.real_es_id
    }

    fn es_type(&self) -> EsType {
        match self.fmt.cat {
            EsCategory::Video => EsType::Video,
            EsCategory::Audio => EsType::Audio,
            _ => EsType::Other,
        }
    }
}

/// Command discriminant types matching `CommandsQueue` command kinds.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CommandType {
    EsOutAdd,
    EsOutSend,
    EsOutDel,
    EsOutControlPcr,
    EsOutControlResetPcr,
    EsOutDestroy,
    EsOutMeta,
    EsOutMilestone,
    EsOutMediaProgress,
}

/// Queued command executed against an `AbstractFakeEsOut`.
#[derive(Debug, Clone, PartialEq)]
pub enum AdaptiveCommand {
    EsOutAdd {
        fake_id: FakeEsIdKey,
    },
    EsOutSend {
        fake_id: FakeEsIdKey,
        times: Times,
        block: VlcFrame,
    },
    EsOutDel {
        fake_id: FakeEsIdKey,
    },
    EsOutControlPcr {
        group: i32,
        times: Times,
        pcr: VlcTick,
    },
    EsOutControlResetPcr,
    EsOutDestroy,
    EsOutMeta {
        group: i32,
        meta: VlcMeta,
    },
    EsOutMilestone,
    EsOutMediaProgress {
        times: Times,
    },
}

impl AdaptiveCommand {
    /// Returns the command's discriminant type (`AbstractCommand::getType`).
    pub fn command_type(&self) -> CommandType {
        match self {
            Self::EsOutAdd { .. } => CommandType::EsOutAdd,
            Self::EsOutSend { .. } => CommandType::EsOutSend,
            Self::EsOutDel { .. } => CommandType::EsOutDel,
            Self::EsOutControlPcr { .. } => CommandType::EsOutControlPcr,
            Self::EsOutControlResetPcr => CommandType::EsOutControlResetPcr,
            Self::EsOutDestroy => CommandType::EsOutDestroy,
            Self::EsOutMeta { .. } => CommandType::EsOutMeta,
            Self::EsOutMilestone => CommandType::EsOutMilestone,
            Self::EsOutMediaProgress { .. } => CommandType::EsOutMediaProgress,
        }
    }

    /// Returns the associated `Times` (`AbstractCommand::getTimes`).
    pub fn times(&self) -> Times {
        match self {
            Self::EsOutSend { times, .. }
            | Self::EsOutControlPcr { times, .. }
            | Self::EsOutMediaProgress { times } => *times,
            _ => Times::default(),
        }
    }

    /// Executes this command against `out` (`AbstractCommand::Execute`).
    pub fn execute(self, out: &dyn AbstractFakeEsOut) {
        match self {
            Self::EsOutAdd { fake_id } => out.create_or_recycle_real_es_id(fake_id),
            Self::EsOutSend { fake_id, block, .. } => out.send_data(fake_id, block),
            Self::EsOutDel { fake_id } => out.recycle(fake_id),
            Self::EsOutMeta { group, meta } => out.send_meta(group, &meta),
            Self::EsOutMilestone => out.milestone_reached(),
            Self::EsOutControlPcr { .. }
            | Self::EsOutControlResetPcr
            | Self::EsOutDestroy
            | Self::EsOutMediaProgress { .. } => {}
        }
    }
}

/// Abstract command queue interface (`adaptive::AbstractCommandsQueue`).
pub trait AbstractCommandsQueue: Send {
    fn schedule(&mut self, command: AdaptiveCommand, es_type: EsType);
    fn abort(&mut self, reset: bool);
    fn commit(&mut self);
    fn is_empty(&self) -> bool;
    fn pop_front(&mut self) -> Option<AdaptiveCommand>;
}

/// Default FIFO command queue (`adaptive::CommandsQueue`).
#[derive(Debug, Default)]
pub struct CommandsQueue {
    incoming: VecDeque<AdaptiveCommand>,
    commands: VecDeque<AdaptiveCommand>,
}

impl CommandsQueue {
    /// Creates an empty `CommandsQueue`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Drains and executes all committed commands against `out`.
    pub fn process_all(&mut self, out: &dyn AbstractFakeEsOut) -> usize {
        self.commit();
        let mut count = 0;
        while let Some(cmd) = self.commands.pop_front() {
            cmd.execute(out);
            count += 1;
        }
        count
    }

    /// Returns a slice-like snapshot count of committed + incoming commands.
    pub fn len(&self) -> usize {
        self.incoming.len() + self.commands.len()
    }
}

impl AbstractCommandsQueue for CommandsQueue {
    fn schedule(&mut self, command: AdaptiveCommand, _es_type: EsType) {
        self.incoming.push_back(command);
    }

    fn abort(&mut self, reset: bool) {
        self.incoming.clear();
        if reset {
            self.commands.clear();
        }
    }

    fn commit(&mut self) {
        while let Some(cmd) = self.incoming.pop_front() {
            self.commands.push_back(cmd);
        }
    }

    fn is_empty(&self) -> bool {
        self.incoming.is_empty() && self.commands.is_empty()
    }

    fn pop_front(&mut self) -> Option<AdaptiveCommand> {
        self.commands
            .pop_front()
            .or_else(|| self.incoming.pop_front())
    }
}

/// Factory creating commands for `FakeESOut` (`adaptive::CommandsFactory`).
pub trait CommandsFactory: Send + Sync {
    fn create_es_out_send_command(
        &self,
        fake_id: FakeEsIdKey,
        times: SegmentTimes,
        block: VlcFrame,
    ) -> Option<AdaptiveCommand>;
    fn create_es_out_del_command(&self, fake_id: FakeEsIdKey) -> Option<AdaptiveCommand>;
    fn create_es_out_add_command(&self, fake_id: FakeEsIdKey) -> Option<AdaptiveCommand>;
    fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    ) -> Option<AdaptiveCommand>;
    fn create_es_out_control_reset_pcr_command(&self) -> Option<AdaptiveCommand>;
    fn create_es_out_destroy_command(&self) -> Option<AdaptiveCommand>;
    fn create_es_out_meta_command(&self, group: i32, meta: &VlcMeta) -> Option<AdaptiveCommand>;
    fn create_es_out_milestone_command(&self) -> Option<AdaptiveCommand>;
    fn create_es_out_media_progress_command(&self, times: SegmentTimes)
        -> Option<AdaptiveCommand>;
}

/// Standard `CommandsFactory` implementation.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultCommandsFactory;

impl CommandsFactory for DefaultCommandsFactory {
    fn create_es_out_send_command(
        &self,
        fake_id: FakeEsIdKey,
        times: SegmentTimes,
        block: VlcFrame,
    ) -> Option<AdaptiveCommand> {
        let continuous = block.dts;
        Some(AdaptiveCommand::EsOutSend {
            fake_id,
            times: Times::new(times, continuous),
            block,
        })
    }

    fn create_es_out_del_command(&self, fake_id: FakeEsIdKey) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutDel { fake_id })
    }

    fn create_es_out_add_command(&self, fake_id: FakeEsIdKey) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutAdd { fake_id })
    }

    fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    ) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutControlPcr {
            group,
            times: Times::new(times, pcr),
            pcr,
        })
    }

    fn create_es_out_control_reset_pcr_command(&self) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutControlResetPcr)
    }

    fn create_es_out_destroy_command(&self) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutDestroy)
    }

    fn create_es_out_meta_command(&self, group: i32, meta: &VlcMeta) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutMeta {
            group,
            meta: meta.clone(),
        })
    }

    fn create_es_out_milestone_command(&self) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutMilestone)
    }

    fn create_es_out_media_progress_command(
        &self,
        times: SegmentTimes,
    ) -> Option<AdaptiveCommand> {
        Some(AdaptiveCommand::EsOutMediaProgress {
            times: Times::new(times, VLC_TICK_INVALID),
        })
    }
}

/// Abstract fake ES output interface (`adaptive::AbstractFakeEsOut`).
pub trait AbstractFakeEsOut: Send + Sync {
    fn milestone_reached(&self);
    fn recycle(&self, id: FakeEsIdKey);
    fn create_or_recycle_real_es_id(&self, id: FakeEsIdKey);
    fn set_priority(&self, priority: i32);
    fn send_data(&self, id: FakeEsIdKey, block: VlcFrame);
    fn send_meta(&self, group: i32, meta: &VlcMeta);

    fn es_out_add(&self, fmt: &EsFormat) -> Option<FakeEsIdKey>;
    fn es_out_send(&self, id: FakeEsIdKey, block: VlcFrame) -> VlcResult<()>;
    fn es_out_del(&self, id: FakeEsIdKey);
    fn es_out_control(&self, query: FakeEsOutControl<'_>) -> VlcResult<FakeEsOutControlResult>;
    fn es_out_destroy(&self);
}

/// Static callback adapter mirroring `adaptive::EsOutCallbacks`.
pub struct EsOutCallbacks;

impl EsOutCallbacks {
    pub fn es_out_add(fake_es: &dyn AbstractFakeEsOut, fmt: &EsFormat) -> Option<FakeEsIdKey> {
        fake_es.es_out_add(fmt)
    }

    pub fn es_out_send(
        fake_es: &dyn AbstractFakeEsOut,
        id: FakeEsIdKey,
        block: VlcFrame,
    ) -> VlcResult<()> {
        fake_es.es_out_send(id, block)
    }

    pub fn es_out_del(fake_es: &dyn AbstractFakeEsOut, id: FakeEsIdKey) {
        fake_es.es_out_del(id);
    }

    pub fn es_out_control(
        fake_es: &dyn AbstractFakeEsOut,
        query: FakeEsOutControl<'_>,
    ) -> VlcResult<FakeEsOutControlResult> {
        fake_es.es_out_control(query)
    }

    pub fn es_out_destroy(fake_es: &dyn AbstractFakeEsOut) {
        fake_es.es_out_destroy();
    }
}

/// Timestamp synchronization tracking (`associated` / `expected` structs in `FakeESOut`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct TimestampOffsetState {
    timestamp: VlcTick,
    timestamp_set: bool,
    offset_calculated: bool,
}

impl Default for TimestampOffsetState {
    fn default() -> Self {
        Self {
            timestamp: VLC_TICK_INVALID,
            timestamp_set: false,
            offset_calculated: false,
        }
    }
}

/// PCR trustworthiness state machine (`FakeESOut::PcrStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PcrStatus {
    WaitingFirst,
    Evaluating,
    Valid,
    Broken,
}

/// Inner state protected by `FakeEsOut`'s mutex.
pub struct FakeEsOutState {
    real_es_out: Box<dyn RealEsOut>,
    extrainfo: Option<Box<dyn ExtraFmtInfoInterface>>,
    commands_queue: Arc<Mutex<dyn AbstractCommandsQueue>>,
    commands_factory: Box<dyn CommandsFactory>,
    associated: TimestampOffsetState,
    expected: TimestampOffsetState,
    timestamps_offset: VlcTick,
    priority: i32,
    in_commands_group: bool,
    replace_es: bool,
    pcr_status: PcrStatus,
    pcr_comparison: VlcTick,
    fake_es_id_list: VecDeque<FakeEsOutId>,
    recycle_candidates: VecDeque<FakeEsOutId>,
    declared: VecDeque<FakeEsOutId>,
    start_times: SegmentTimes,
    synchronization_reference: SynchronizationReference,
    src_id: SrcId,
}

impl FakeEsOutState {
    /// Returns the shared handle to the commands queue (`FakeESOut::commandsQueue`).
    pub fn commands_queue(&self) -> Arc<Mutex<dyn AbstractCommandsQueue>> {
        Arc::clone(&self.commands_queue)
    }

    /// Returns a reference to the commands factory (`FakeESOut::commandsFactory`).
    pub fn commands_factory(&self) -> &dyn CommandsFactory {
        self.commands_factory.as_ref()
    }

    /// Resets expected, associated, and segment start timestamps (`FakeESOut::resetTimestamps`).
    pub fn reset_timestamps(&mut self) {
        self.set_expected_timestamp(VLC_TICK_INVALID);
        self.set_associated_timestamp(VLC_TICK_INVALID);
        self.start_times = SegmentTimes::default();
    }

    /// Configures expected playlist timestamp for streams starting near 0 (`FakeESOut::setExpectedTimestamp`).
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

    /// Configures associated timestamp mapping (`FakeESOut::setAssociatedTimestamp(vlc_tick_t)`).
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

    /// Configures explicit MPEG-TS to muxed timestamp offset (`FakeESOut::setAssociatedTimestamp(mpegts, muxed)`).
    pub fn set_associated_timestamp_with_muxed(&mut self, mpegts: VlcTick, muxed: VlcTick) {
        if mpegts == VLC_TICK_INVALID {
            self.set_associated_timestamp(mpegts);
        } else {
            self.associated.timestamp_set = true;
            self.associated.offset_calculated = true;
            self.timestamps_offset = mpegts.saturating_sub(muxed);
        }
    }

    /// Installs an extra format metadata provider (`FakeESOut::setExtraInfoProvider`).
    pub fn set_extra_info_provider(&mut self, extra: Option<Box<dyn ExtraFmtInfoInterface>>) {
        self.extrainfo = extra;
    }

    /// Sets whether incompatible same-category recycled ES IDs are replaced (`b_replace_es`).
    pub fn set_replace_es(&mut self, replace: bool) {
        self.replace_es = replace;
    }

    /// Sets the priority applied to newly added ES formats (`FakeESOut::setPriority`).
    pub fn set_priority(&mut self, priority: i32) {
        self.priority = priority;
    }

    /// Returns the number of active (or pre-declared) elementary streams (`FakeESOut::esCount`).
    pub fn es_count(&self) -> usize {
        if !self.declared.is_empty() {
            return self.declared.len();
        }
        self.fake_es_id_list
            .iter()
            .filter(|id| id.real_es_id().is_some())
            .count()
    }

    /// Returns true if segment media start time is set (`FakeESOut::hasSegmentStartTimes`).
    pub fn has_segment_start_times(&self) -> bool {
        self.start_times.media != VLC_TICK_INVALID
    }

    /// Sets segment start times (`FakeESOut::setSegmentStartTimes`).
    pub fn set_segment_start_times(&mut self, times: SegmentTimes) {
        self.start_times = times;
    }

    /// Schedules a media progress command (`FakeESOut::setSegmentProgressTimes`).
    pub fn set_segment_progress_times(&mut self, times: SegmentTimes) {
        if let Some(cmd) = self
            .commands_factory
            .create_es_out_media_progress_command(times)
        {
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, EsType::Other);
            }
        }
    }

    /// Returns true if a valid synchronization reference is active (`FakeESOut::hasSynchronizationReference`).
    pub fn has_synchronization_reference(&self) -> bool {
        self.synchronization_reference.1.continuous != VLC_TICK_INVALID
    }

    /// Sets the synchronization reference (`FakeESOut::setSynchronizationReference`).
    pub fn set_synchronization_reference(&mut self, r: SynchronizationReference) {
        self.synchronization_reference = r;
    }

    /// Returns a copy of the current synchronization reference.
    pub fn synchronization_reference(&self) -> SynchronizationReference {
        self.synchronization_reference
    }

    /// Sets the current source ID (`FakeESOut::setSrcID`).
    pub fn set_src_id(&mut self, s: SrcId) {
        self.src_id = s;
    }

    /// Configures PCR trust evaluation (`FakeESOut::setPCRTrusted`).
    pub fn set_pcr_trusted(&mut self, trusted: bool) {
        self.pcr_status = if trusted {
            PcrStatus::Valid
        } else {
            PcrStatus::WaitingFirst
        };
        self.pcr_comparison = VLC_TICK_INVALID;
    }

    /// Returns the current PCR evaluation status.
    pub fn pcr_status(&self) -> PcrStatus {
        self.pcr_status
    }

    /// Schedules a PCR reset command (`FakeESOut::schedulePCRReset`).
    pub fn schedule_pcr_reset(&mut self) {
        if let Some(cmd) = self
            .commands_factory
            .create_es_out_control_reset_pcr_command()
        {
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, EsType::Other);
            }
        }
    }

    /// Queues deletion commands for all non-deleting ES IDs (`FakeESOut::scheduleAllForDeletion`).
    pub fn schedule_all_for_deletion(&mut self) {
        for es_id in &mut self.fake_es_id_list {
            if !es_id.scheduled_for_deletion() {
                if let Some(cmd) = self.commands_factory.create_es_out_del_command(es_id.key()) {
                    if let Ok(mut queue) = self.commands_queue.lock() {
                        queue.schedule(cmd, es_id.es_type());
                    }
                    es_id.set_scheduled_for_deletion();
                }
            }
        }
    }

    /// Aborts all queued commands and moves all active ES IDs into `recycle_candidates` (`FakeESOut::recycleAll`).
    pub fn recycle_all(&mut self) {
        if let Ok(mut queue) = self.commands_queue.lock() {
            queue.abort(true);
            debug_assert!(queue.is_empty());
        }
        while let Some(es_id) = self.fake_es_id_list.pop_front() {
            self.recycle_candidates.push_back(es_id);
        }
    }

    /// Garbage-collects declared and recycled ES IDs from the real ES out (`FakeESOut::gc`).
    pub fn gc(&mut self) {
        while let Some(decl) = self.declared.pop_back() {
            self.recycle_candidates.push_front(decl);
        }

        if self.recycle_candidates.is_empty() {
            return;
        }

        while let Some(cand) = self.recycle_candidates.pop_front() {
            if let Some(real_id) = cand.real_es_id() {
                let _ = self.real_es_out.control(EsOutControl::SetEsState {
                    id: real_id,
                    enabled: false,
                });
                self.real_es_out.del(real_id);
            }
        }
    }

    /// Returns true if any declared or active ES is currently selected (`FakeESOut::hasSelectedEs()`).
    pub fn has_selected_es(&mut self) -> bool {
        let declared_ids: Vec<Option<RealEsId>> =
            self.declared.iter().map(|id| id.real_es_id()).collect();
        for real_id in declared_ids {
            if self.has_selected_real_es(real_id) {
                return true;
            }
        }
        let active_ids: Vec<Option<RealEsId>> = self
            .fake_es_id_list
            .iter()
            .map(|id| id.real_es_id())
            .collect();
        for real_id in active_ids {
            if self.has_selected_real_es(real_id) {
                return true;
            }
        }
        false
    }

    /// Returns true if the given `FakeEsIdKey` maps to a selected real ES (`FakeESOut::hasSelectedEs(id)`).
    pub fn has_selected_es_by_key(&mut self, key: FakeEsIdKey) -> bool {
        let real_id = self
            .declared
            .iter()
            .chain(self.fake_es_id_list.iter())
            .chain(self.recycle_candidates.iter())
            .find(|id| id.key() == key)
            .and_then(|id| id.real_es_id());
        self.has_selected_real_es(real_id)
    }

    fn has_selected_real_es(&mut self, real_id: Option<RealEsId>) -> bool {
        if let Some(id) = real_id {
            matches!(
                self.real_es_out.control(EsOutControl::GetEsState { id }),
                Ok(Some(true))
            )
        } else {
            false
        }
    }

    /// Returns true when recycle candidates are still pending (`FakeESOut::restarting`).
    pub fn restarting(&self) -> bool {
        !self.recycle_candidates.is_empty()
    }

    /// Moves `id` from active list into `recycle_candidates` (`FakeESOut::recycle`).
    pub fn recycle(&mut self, key: FakeEsIdKey) {
        if let Some(pos) = self.fake_es_id_list.iter().position(|id| id.key() == key) {
            if let Some(es_id) = self.fake_es_id_list.remove(pos) {
                self.recycle_candidates.push_back(es_id);
            }
        }
    }

    /// Handles milestone completion by garbage-collecting unused ES IDs (`FakeESOut::milestoneReached`).
    pub fn milestone_reached(&mut self) {
        self.gc();
    }

    /// Schedules a milestone command if a command group was opened (`FakeESOut::scheduleNecessaryMilestone`).
    pub fn schedule_necessary_milestone(&mut self) {
        if self.in_commands_group {
            if let Some(cmd) = self.commands_factory.create_es_out_milestone_command() {
                if let Ok(mut queue) = self.commands_queue.lock() {
                    queue.schedule(cmd, EsType::Other);
                }
            }
            self.in_commands_group = false;
        }
    }

    /// Remaps timestamps using associated/expected offsets (`FakeESOut::fixTimestamp`).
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

    /// Applies 33-bit MPEG-TS rollover unwrapping and continuity offset (`FakeESOut::applyTimestampContinuity`).
    pub fn apply_timestamp_continuity(&mut self, mut ts: VlcTick) -> VlcTick {
        if ts == VLC_TICK_INVALID {
            return ts;
        }

        let seg_demux = self.synchronization_reference.1.segment.demux;
        if seg_demux != VLC_TICK_INVALID {
            while ts.saturating_sub(seg_demux) > MPEG_TS_HALF_ROLLOVER {
                ts = ts.saturating_sub(MPEG_TS_ROLLOVER);
            }
            while seg_demux.saturating_sub(ts) > MPEG_TS_HALF_ROLLOVER {
                ts = ts.saturating_add(MPEG_TS_ROLLOVER);
            }
        }

        let current_seg_demux = self.synchronization_reference.1.segment.demux;
        let current_continuous = self.synchronization_reference.1.continuous;
        if current_seg_demux != VLC_TICK_INVALID && current_continuous != VLC_TICK_INVALID {
            let continuity_offset = current_continuous.saturating_sub(current_seg_demux);

            // Avoid triggering false roll when reference is ~13 hours away.
            if ts.saturating_sub(current_seg_demux) > MPEG_TS_HALF_ROLLOVER / 2 {
                self.synchronization_reference
                    .1
                    .offset_by(MPEG_TS_HALF_ROLLOVER / 2);
            }

            ts = ts.saturating_add(continuity_offset);
            debug_assert!(ts >= VLC_TICK_INVALID);
        } else {
            self.synchronization_reference.1.segment = self.start_times;
            self.synchronization_reference.1.segment.demux = ts;
            self.synchronization_reference.1.continuous = ts;
        }

        ts
    }

    fn create_new_id(&self, fmt: &EsFormat) -> FakeEsOutId {
        let mut fmt_copy = fmt.clone();
        fmt_copy.group = 0; // Always ignore group for adaptive
        fmt_copy.id = -1;
        fmt_copy.priority = self.priority;
        if let Some(extra) = &self.extrainfo {
            extra.fill_extra_fmt_info(&mut fmt_copy);
        }
        FakeEsOutId::with_src_id(&fmt_copy, self.src_id)
    }

    /// Declares an ES ahead of demux data flow (`FakeESOut::declareEs`).
    pub fn declare_es(&mut self, fmt: &EsFormat) {
        if !self.recycle_candidates.is_empty() || !self.fake_es_id_list.is_empty() {
            debug_assert!(self.recycle_candidates.is_empty());
            debug_assert!(self.fake_es_id_list.is_empty());
            return;
        }

        let mut fake_id = self.create_new_id(fmt);
        if let Some(real_id) = self.real_es_out.add(fake_id.fmt()) {
            fake_id.set_real_es_id(Some(real_id));
            self.declared.push_front(fake_id);
        }
    }

    /// Creates or recycles a real downstream ES ID for `key` (`FakeESOut::createOrRecycleRealEsID`).
    pub fn create_or_recycle_real_es_id(&mut self, key: FakeEsIdKey) {
        // Declared ES are temporary until real ES declaration arrives.
        while let Some(decl) = self.declared.pop_back() {
            self.recycle_candidates.push_front(decl);
        }

        let Some(target_idx) = self.fake_es_id_list.iter().position(|id| id.key() == key) else {
            return;
        };
        let target_snapshot = self.fake_es_id_list[target_idx].clone();

        let mut real_id: Option<RealEsId> = None;
        let mut preexisting = false;
        let mut selected = false;
        let mut matched_idx: Option<usize> = None;

        for idx in 0..self.recycle_candidates.len() {
            let is_compat = self.recycle_candidates[idx].is_compatible(&target_snapshot);
            if is_compat {
                real_id = self.recycle_candidates[idx].real_es_id();
                self.recycle_candidates[idx].set_real_es_id(None);
                matched_idx = Some(idx);
                break;
            }

            let cand_cat = self.recycle_candidates[idx].fmt().cat;
            let cand_real = self.recycle_candidates[idx].real_es_id();
            if cand_cat == target_snapshot.fmt().cat && cand_real.is_some() {
                if self.replace_es {
                    preexisting = true;
                    if !selected {
                        selected = self.has_selected_real_es(cand_real);
                    }
                } else if let Some(rid) = cand_real {
                    real_id = Some(rid);
                    self.recycle_candidates[idx].set_real_es_id(None);
                    let _ = self.real_es_out.control(EsOutControl::SetEsFmt {
                        id: rid,
                        fmt: target_snapshot.fmt(),
                    });
                    matched_idx = Some(idx);
                    break;
                }
            }
        }

        if let Some(idx) = matched_idx {
            let _ = self.recycle_candidates.remove(idx);
        }

        if real_id.is_none() {
            let mut fmt = target_snapshot.fmt().clone();
            if preexisting && !selected {
                fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
            } else {
                fmt.priority = self.priority;
            }
            real_id = self.real_es_out.add(&fmt);
            if preexisting && selected {
                if let Some(rid) = real_id {
                    let _ = self.real_es_out.control(EsOutControl::SetEs(rid));
                }
            }
        }

        if let Some(entry) = self.fake_es_id_list.get_mut(target_idx) {
            entry.set_real_es_id(real_id);
        }
    }

    /// Sends a media frame through the real ES out (`FakeESOut::sendData`).
    pub fn send_data(&mut self, key: FakeEsIdKey, block: VlcFrame) {
        self.gc();
        let real_id = self
            .fake_es_id_list
            .iter()
            .find(|id| id.key() == key)
            .and_then(|id| id.real_es_id());
        if let Some(rid) = real_id {
            let _ = self.real_es_out.send(rid, block);
        }
        self.gc();
    }

    /// Forwards group metadata to the real ES out (`FakeESOut::sendMeta`).
    pub fn send_meta(&mut self, group: i32, meta: &VlcMeta) {
        let _ = self
            .real_es_out
            .control(EsOutControl::SetGroupMeta { group, meta });
    }

    /// Demuxer callback: registers a new fake ES (`FakeESOut::esOutAdd`).
    pub fn es_out_add(&mut self, fmt: &EsFormat) -> Option<FakeEsIdKey> {
        if !matches!(
            fmt.cat,
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu
        ) {
            return None;
        }

        let es_id = self.create_new_id(fmt);
        debug_assert!(!es_id.scheduled_for_deletion());
        let key = es_id.key();
        let es_type = es_id.es_type();
        if let Some(cmd) = self.commands_factory.create_es_out_add_command(key) {
            self.fake_es_id_list.push_back(es_id);
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, es_type);
            }
            self.in_commands_group = true;
            Some(key)
        } else {
            None
        }
    }

    /// Demuxer callback: timestamps and queues a media block (`FakeESOut::esOutSend`).
    pub fn es_out_send(&mut self, key: FakeEsIdKey, mut block: VlcFrame) -> VlcResult<()> {
        self.schedule_necessary_milestone();

        let (es_type, is_deleting) = self
            .fake_es_id_list
            .iter()
            .find(|id| id.key() == key)
            .map(|id| (id.es_type(), id.scheduled_for_deletion()))
            .unwrap_or((EsType::Other, false));
        debug_assert!(!is_deleting);

        block.dts = self.fix_timestamp(block.dts);
        block.pts = self.fix_timestamp(block.pts);

        if !self.has_synchronization_reference() && block.dts != VLC_TICK_INVALID {
            self.synchronization_reference.1.segment = self.start_times;
            self.synchronization_reference.1.continuous = block.dts;
            self.synchronization_reference.1.segment.demux = block.dts;
            debug_assert!(self.has_synchronization_reference());
        }

        block.dts = self.apply_timestamp_continuity(block.dts);
        block.pts = self.apply_timestamp_continuity(block.pts);

        let mut times = SegmentTimes::default();
        if block.dts != VLC_TICK_INVALID {
            times = self.synchronization_reference.1.segment;
            times.offset_by(block.dts.saturating_sub(times.demux));
            debug_assert!(times.media != VLC_TICK_INVALID);
            self.pcr_comparison = block.dts;
        }

        if let Some(cmd) = self
            .commands_factory
            .create_es_out_send_command(key, times, block)
        {
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, es_type);
            }
            Ok(())
        } else {
            Err(VlcError::Generic("failed to allocate send command".into()))
        }
    }

    /// Demuxer callback: marks a fake ES for deletion (`FakeESOut::esOutDel`).
    pub fn es_out_del(&mut self, key: FakeEsIdKey) {
        if let Some(cmd) = self.commands_factory.create_es_out_del_command(key) {
            let mut es_type = EsType::Other;
            if let Some(es_id) = self.fake_es_id_list.iter_mut().find(|id| id.key() == key) {
                es_id.set_scheduled_for_deletion();
                es_type = es_id.es_type();
            }
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, es_type);
            }
        }
        self.in_commands_group = true;
    }

    /// Demuxer callback: handles control queries (`FakeESOut::esOutControl`).
    pub fn es_out_control(
        &mut self,
        query: FakeEsOutControl<'_>,
    ) -> VlcResult<FakeEsOutControlResult> {
        self.schedule_necessary_milestone();

        match query {
            FakeEsOutControl::SetPcr(pcr_raw) => self.handle_set_pcr(0, pcr_raw),
            FakeEsOutControl::SetGroupPcr { group, pcr } => self.handle_set_pcr(group, pcr),
            FakeEsOutControl::SetGroupMeta { group: _, meta } => {
                if let Some(cmd) = self.commands_factory.create_es_out_meta_command(-1, meta) {
                    if let Ok(mut queue) = self.commands_queue.lock() {
                        queue.schedule(cmd, EsType::Other);
                    }
                    Ok(FakeEsOutControlResult::Ok)
                } else {
                    Err(VlcError::Generic("failed to allocate meta command".into()))
                }
            }
            FakeEsOutControl::GetEsState(_) => Ok(FakeEsOutControlResult::EsState(true)),
            FakeEsOutControl::SetEs(_)
            | FakeEsOutControl::SetEsDefault(_)
            | FakeEsOutControl::SetEsState { .. } => Ok(FakeEsOutControlResult::Ok),
            FakeEsOutControl::Other(code) => Err(VlcError::Unsupported(format!(
                "unsupported fake es_out control query: {code}"
            ))),
        }
    }

    fn handle_set_pcr(&mut self, group: i32, mut pcr: VlcTick) -> VlcResult<FakeEsOutControlResult> {
        let mut times = SegmentTimes::default();

        if self.pcr_status != PcrStatus::WaitingFirst
            && self.synchronization_reference.1.segment.demux != VLC_TICK_INVALID
        {
            pcr = self.fix_timestamp(pcr);
            pcr = self.apply_timestamp_continuity(pcr);
            times = self.synchronization_reference.1.segment;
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
            if pcr.saturating_sub(self.pcr_comparison).abs() > vlc_tick_from_sec(2) {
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
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, EsType::Other);
            }
            Ok(FakeEsOutControlResult::Ok)
        } else {
            Err(VlcError::Generic("failed to allocate PCR command".into()))
        }
    }

    /// Demuxer callback: queues an ES out destroy command (`FakeESOut::esOutDestroy`).
    pub fn es_out_destroy(&mut self) {
        self.schedule_necessary_milestone();
        if let Some(cmd) = self.commands_factory.create_es_out_destroy_command() {
            if let Ok(mut queue) = self.commands_queue.lock() {
                queue.schedule(cmd, EsType::Other);
            }
        }
    }
}

/// RAII lock guard mirroring `FakeESOut::LockedFakeEsOut`.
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

/// Thread-safe `FakeESOut` mirroring `adaptive::FakeESOut`.
pub struct FakeEsOut {
    state: Mutex<FakeEsOutState>,
}

impl FakeEsOut {
    /// Creates a new `FakeEsOut` (`FakeESOut::FakeESOut`).
    pub fn new(
        real_es_out: Box<dyn RealEsOut>,
        commands_queue: Arc<Mutex<dyn AbstractCommandsQueue>>,
        commands_factory: Box<dyn CommandsFactory>,
    ) -> Self {
        Self {
            state: Mutex::new(FakeEsOutState {
                real_es_out,
                extrainfo: None,
                commands_queue,
                commands_factory,
                associated: TimestampOffsetState::default(),
                expected: TimestampOffsetState::default(),
                timestamps_offset: 0,
                priority: ES_PRIORITY_SELECTABLE_MIN,
                in_commands_group: false,
                replace_es: true,
                pcr_status: PcrStatus::Valid,
                pcr_comparison: VLC_TICK_INVALID,
                fake_es_id_list: VecDeque::new(),
                recycle_candidates: VecDeque::new(),
                declared: VecDeque::new(),
                start_times: SegmentTimes::default(),
                synchronization_reference: (0, Times::default()),
                src_id: SrcId::dummy(),
            }),
        }
    }

    /// Acquires the internal mutex and returns a RAII guard (`FakeESOut::WithLock`).
    pub fn with_lock(&self) -> LockedFakeEsOut<'_> {
        let guard = match self.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        LockedFakeEsOut { guard }
    }
}

impl Drop for FakeEsOut {
    fn drop(&mut self) {
        let state = match self.state.get_mut() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.recycle_all();
        state.gc();
    }
}

impl AbstractFakeEsOut for FakeEsOut {
    fn milestone_reached(&self) {
        self.with_lock().milestone_reached();
    }

    fn recycle(&self, id: FakeEsIdKey) {
        self.with_lock().recycle(id);
    }

    fn create_or_recycle_real_es_id(&self, id: FakeEsIdKey) {
        self.with_lock().create_or_recycle_real_es_id(id);
    }

    fn set_priority(&self, priority: i32) {
        self.with_lock().set_priority(priority);
    }

    fn send_data(&self, id: FakeEsIdKey, block: VlcFrame) {
        self.with_lock().send_data(id, block);
    }

    fn send_meta(&self, group: i32, meta: &VlcMeta) {
        self.with_lock().send_meta(group, meta);
    }

    fn es_out_add(&self, fmt: &EsFormat) -> Option<FakeEsIdKey> {
        self.with_lock().es_out_add(fmt)
    }

    fn es_out_send(&self, id: FakeEsIdKey, block: VlcFrame) -> VlcResult<()> {
        self.with_lock().es_out_send(id, block)
    }

    fn es_out_del(&self, id: FakeEsIdKey) {
        self.with_lock().es_out_del(id);
    }

    fn es_out_control(&self, query: FakeEsOutControl<'_>) -> VlcResult<FakeEsOutControlResult> {
        self.with_lock().es_out_control(query)
    }

    fn es_out_destroy(&self) {
        self.with_lock().es_out_destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockRealEsOut {
        next_id: u64,
        added: Vec<(RealEsId, EsFormat)>,
        deleted: Vec<RealEsId>,
        sent: Vec<(RealEsId, VlcFrame)>,
        selected: HashMap<RealEsId, bool>,
        meta_calls: Vec<(i32, VlcMeta)>,
    }

    impl RealEsOut for MockRealEsOut {
        fn add(&mut self, fmt: &EsFormat) -> Option<RealEsId> {
            self.next_id += 1;
            let id = RealEsId(self.next_id);
            self.added.push((id, fmt.clone()));
            self.selected.insert(id, true);
            Some(id)
        }

        fn send(&mut self, id: RealEsId, block: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, block));
            Ok(())
        }

        fn del(&mut self, id: RealEsId) {
            self.deleted.push(id);
            self.selected.remove(&id);
        }

        fn control(&mut self, query: EsOutControl<'_>) -> VlcResult<Option<bool>> {
            match query {
                EsOutControl::SetEs(id) => {
                    self.selected.insert(id, true);
                    Ok(None)
                }
                EsOutControl::SetEsState { id, enabled } => {
                    self.selected.insert(id, enabled);
                    Ok(None)
                }
                EsOutControl::GetEsState { id } => {
                    Ok(Some(*self.selected.get(&id).unwrap_or(&false)))
                }
                EsOutControl::SetGroupMeta { group, meta } => {
                    self.meta_calls.push((group, meta.clone()));
                    Ok(None)
                }
                _ => Ok(None),
            }
        }
    }

    fn drain_and_execute(fake: &FakeEsOut, queue: &Arc<Mutex<dyn AbstractCommandsQueue>>) {
        let mut drained = Vec::new();
        {
            let mut q = queue.lock().unwrap();
            q.commit();
            while let Some(cmd) = q.pop_front() {
                drained.push(cmd);
            }
        }
        for cmd in drained {
            cmd.execute(fake);
        }
    }

    #[test]
    fn test_timestamp_fix_and_rollover_continuity() {
        let real = Box::new(MockRealEsOut::default());
        let queue = Arc::new(Mutex::new(CommandsQueue::new()));
        let fake = FakeEsOut::new(real, queue, Box::new(DefaultCommandsFactory));

        let mut guard = fake.with_lock();
        // Smooth-style expected timestamp for stream starting near 0
        guard.set_expected_timestamp(vlc_tick_from_sec(100));
        let fixed_0 = guard.fix_timestamp(vlc_tick_from_ms(200));
        assert_eq!(fixed_0, vlc_tick_from_sec(100));
        let fixed_1 = guard.fix_timestamp(vlc_tick_from_ms(500));
        assert_eq!(fixed_1, vlc_tick_from_sec(100) + vlc_tick_from_ms(300));

        // Reset and test associated timestamp mapping
        guard.reset_timestamps();
        guard.set_associated_timestamp_with_muxed(vlc_tick_from_sec(50), vlc_tick_from_sec(10));
        assert_eq!(
            guard.fix_timestamp(vlc_tick_from_sec(15)),
            vlc_tick_from_sec(55)
        );

        // Continuity across 33-bit MPEG-TS rollover
        guard.reset_timestamps();
        let near_wrap = MPEG_TS_ROLLOVER - vlc_tick_from_sec(2);
        let first = guard.apply_timestamp_continuity(near_wrap);
        assert_eq!(first, near_wrap);
        // Wrapped timestamp 1 second after 0 should unwrap forward by MPEG_TS_ROLLOVER
        let wrapped = guard.apply_timestamp_continuity(vlc_tick_from_sec(1));
        assert_eq!(wrapped, MPEG_TS_ROLLOVER + vlc_tick_from_sec(1));
    }

    #[test]
    fn test_pcr_trust_evaluation() {
        let real = Box::new(MockRealEsOut::default());
        let queue: Arc<Mutex<dyn AbstractCommandsQueue>> =
            Arc::new(Mutex::new(CommandsQueue::new()));
        let fake = FakeEsOut::new(real, Arc::clone(&queue), Box::new(DefaultCommandsFactory));

        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"mp4v"));
        let key = EsOutCallbacks::es_out_add(&fake, &fmt).expect("video ES accepted");

        {
            let mut guard = fake.with_lock();
            guard.set_segment_start_times(SegmentTimes::new(
                VLC_TICK_0,
                vlc_tick_from_sec(10),
                VLC_TICK_INVALID,
            ));
            guard.set_pcr_trusted(false);
            assert_eq!(guard.pcr_status(), PcrStatus::WaitingFirst);
        }

        // First PCR transitions WaitingFirst -> Evaluating
        assert_eq!(
            EsOutCallbacks::es_out_control(&fake, FakeEsOutControl::SetPcr(vlc_tick_from_sec(1))),
            Ok(FakeEsOutControlResult::Ok)
        );
        assert_eq!(fake.with_lock().pcr_status(), PcrStatus::Evaluating);

        // Send frame at 10s to set pcr_comparison = 10s
        let mut frame = VlcFrame::new(vec![1, 2, 3]);
        frame.dts = vlc_tick_from_sec(10);
        frame.pts = vlc_tick_from_sec(10);
        assert!(EsOutCallbacks::es_out_send(&fake, key, frame).is_ok());

        // Bogus PCR at 20s (> 2s away from 10s) transitions Evaluating -> Broken
        assert_eq!(
            EsOutCallbacks::es_out_control(
                &fake,
                FakeEsOutControl::SetGroupPcr {
                    group: 1,
                    pcr: vlc_tick_from_sec(20),
                }
            ),
            Ok(FakeEsOutControlResult::Ok)
        );
        assert_eq!(fake.with_lock().pcr_status(), PcrStatus::Broken);

        // Reset trust and verify close PCR transitions Evaluating -> Valid
        {
            let mut guard = fake.with_lock();
            guard.set_pcr_trusted(false);
        }
        let _ = EsOutCallbacks::es_out_control(&fake, FakeEsOutControl::SetPcr(vlc_tick_from_sec(10)));
        let mut frame2 = VlcFrame::new(vec![4, 5, 6]);
        frame2.dts = vlc_tick_from_sec(10);
        frame2.pts = vlc_tick_from_sec(10);
        assert!(EsOutCallbacks::es_out_send(&fake, key, frame2).is_ok());
        let _ = EsOutCallbacks::es_out_control(
            &fake,
            FakeEsOutControl::SetPcr(vlc_tick_from_sec(10) + vlc_tick_from_ms(500)),
        );
        assert_eq!(fake.with_lock().pcr_status(), PcrStatus::Valid);
    }

    #[test]
    fn test_add_send_recycle_and_compatibility() {
        let real = Box::new(MockRealEsOut::default());
        let queue: Arc<Mutex<dyn AbstractCommandsQueue>> =
            Arc::new(Mutex::new(CommandsQueue::new()));
        let fake = FakeEsOut::new(real, Arc::clone(&queue), Box::new(DefaultCommandsFactory));

        // Data ES should be rejected by esOutAdd
        let data_fmt = EsFormat::new(EsCategory::Data, VlcFourcc::from_bytes(*b"data"));
        assert!(EsOutCallbacks::es_out_add(&fake, &data_fmt).is_none());

        let mut audio_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        audio_fmt.audio_rate = 48_000;
        audio_fmt.audio_channels = 2;

        {
            let mut guard = fake.with_lock();
            guard.set_src_id(SrcId::make());
            guard.set_segment_start_times(SegmentTimes::new(
                VLC_TICK_0,
                vlc_tick_from_sec(1),
                VLC_TICK_INVALID,
            ));
            // Declare ES before stream data flows
            guard.declare_es(&audio_fmt);
            assert_eq!(guard.es_count(), 1);
        }

        let key1 = EsOutCallbacks::es_out_add(&fake, &audio_fmt).expect("audio ES added");
        let mut frame = VlcFrame::new(vec![0xAA, 0xBB]);
        frame.dts = vlc_tick_from_sec(5);
        frame.pts = vlc_tick_from_sec(5);
        assert!(EsOutCallbacks::es_out_send(&fake, key1, frame).is_ok());

        drain_and_execute(&fake, &queue);
        assert_eq!(fake.with_lock().es_count(), 1);

        // Delete key1 -> recycle into recycle_candidates
        EsOutCallbacks::es_out_del(&fake, key1);
        drain_and_execute(&fake, &queue);
        assert!(fake.with_lock().restarting());

        // Add compatible audio ES -> should reuse without leaving restarting state after gc
        let key2 = EsOutCallbacks::es_out_add(&fake, &audio_fmt).expect("compatible audio added");
        let mut frame2 = VlcFrame::new(vec![0xCC]);
        frame2.dts = vlc_tick_from_sec(6);
        frame2.pts = vlc_tick_from_sec(6);
        assert!(EsOutCallbacks::es_out_send(&fake, key2, frame2).is_ok());
        drain_and_execute(&fake, &queue);
        assert!(!fake.with_lock().restarting());
        assert_eq!(fake.with_lock().es_count(), 1);
    }
}
