//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/CommandsQueue.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/plumbing/CommandsQueue.hpp` (and companion
//!   definitions from `CommandsQueue.cpp`, `Time.hpp`, `FakeESOutID.hpp`, and `vlc_es_out.h`)
//! - Copyright © 2015 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements adaptive ES command types, a factory trait for command
//! creation/filtering, and the ordered `CommandsQueue` state machine.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use crate::prelude::*;

/// Standard `es_out_query_e` value for `ES_OUT_SET_GROUP_PCR`.
pub const ES_OUT_SET_GROUP_PCR: i32 = 9;
/// Standard `es_out_query_e` value for `ES_OUT_SET_GROUP_META`.
pub const ES_OUT_SET_GROUP_META: i32 = 13;
/// First value usable for private `es_out` control commands (`ES_OUT_PRIVATE_START`).
pub const ES_OUT_PRIVATE_START: i32 = 0x10000;

/// Private adaptive command type for adding an ES (`ES_OUT_PRIVATE_COMMAND_ADD`).
pub const ES_OUT_PRIVATE_COMMAND_ADD: i32 = ES_OUT_PRIVATE_START;
/// Private adaptive command type for deleting an ES (`ES_OUT_PRIVATE_COMMAND_DEL`).
pub const ES_OUT_PRIVATE_COMMAND_DEL: i32 = ES_OUT_PRIVATE_START + 1;
/// Private adaptive command type for destroying the ES out (`ES_OUT_PRIVATE_COMMAND_DESTROY`).
pub const ES_OUT_PRIVATE_COMMAND_DESTROY: i32 = ES_OUT_PRIVATE_START + 2;
/// Private adaptive command type for sending a media block (`ES_OUT_PRIVATE_COMMAND_SEND`).
pub const ES_OUT_PRIVATE_COMMAND_SEND: i32 = ES_OUT_PRIVATE_START + 3;
/// Private adaptive command type for PCR reset / discontinuity (`ES_OUT_PRIVATE_COMMAND_DISCONTINUITY`).
pub const ES_OUT_PRIVATE_COMMAND_DISCONTINUITY: i32 = ES_OUT_PRIVATE_START + 4;
/// Private adaptive command type for segment milestone (`ES_OUT_PRIVATE_COMMAND_MILESTONE`).
pub const ES_OUT_PRIVATE_COMMAND_MILESTONE: i32 = ES_OUT_PRIVATE_START + 5;
/// Private adaptive command type for media buffering progress (`ES_OUT_PRIVATE_COMMAND_PROGRESS`).
pub const ES_OUT_PRIVATE_COMMAND_PROGRESS: i32 = ES_OUT_PRIVATE_START + 6;

/// Elementary stream classification (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

/// Segment-relative demux, media, and display timestamps (`adaptive::SegmentTimes`).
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
    /// Creates a `SegmentTimes` from `demux`, `media`, and `display` ticks.
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    /// Offsets all valid timestamp fields by `v`.
    pub fn offset_by(&mut self, v: VlcTick) {
        if v == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux = self.demux.saturating_add(v);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(v);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(v);
        }
    }
}

/// Combined continuous playback time and segment-relative timestamps (`adaptive::Times`).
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
    /// Creates a `Times` value from segment times and a continuous tick.
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    /// Offsets both continuous and segment timestamps by `v`.
    pub fn offset_by(&mut self, v: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(v);
        }
        self.segment.offset_by(v);
    }
}

/// Interface for a fake ES output identifier (`adaptive::AbstractFakeESOutID`).
pub trait AbstractFakeEsOutId: Send + Sync {
    /// Creates the underlying real ES output track.
    fn create(&self);
    /// Releases the underlying real ES output track.
    fn release(&self);
    /// Sends a frame/block to the underlying ES output track.
    fn send_data(&self, block: VlcFrame);
    /// Returns the elementary stream type.
    fn es_type(&self) -> EsType;
    /// Stable stream identifier used to correlate non-dated packets per ES.
    fn es_identifier(&self) -> usize {
        (self as *const Self as *const ()) as usize
    }
}

/// Interface for the fake ES output sink (`adaptive::AbstractFakeEsOut`).
pub trait AbstractFakeEsOut: Send + Sync {
    /// Signals that a scheduled milestone command has been reached during execution.
    fn milestone_reached(&self);
    /// Forwards group metadata to the output.
    fn send_meta(&self, group: i32, meta: &VlcMeta);
}

/// Base command interface (`adaptive::AbstractCommand`).
pub trait AbstractCommand: Send {
    /// Executes the command against its target ES or output.
    fn execute(&mut self);
    /// Returns the timestamps associated with this command.
    fn get_times(&self) -> &Times;
    /// Returns the VLC ES-out or private adaptive command type identifier.
    fn get_type(&self) -> i32;
    /// Optional stream identifier for ES-scoped commands (`AbstractFakeEsCommand::esIdentifier`).
    fn es_identifier(&self) -> Option<usize> {
        None
    }
}

/// Command sending a media packet/frame to an ES (`adaptive::EsOutSendCommand`).
pub struct EsOutSendCommand {
    p_fakeid: Arc<dyn AbstractFakeEsOutId>,
    p_block: Option<VlcFrame>,
    times: Times,
    cmd_type: i32,
}

impl EsOutSendCommand {
    /// Creates a new send command initialized with segment times and the frame's DTS.
    pub fn new(
        p_fakeid: Arc<dyn AbstractFakeEsOutId>,
        segment_times: SegmentTimes,
        block: VlcFrame,
    ) -> Self {
        let dts = block.dts;
        Self {
            p_fakeid,
            p_block: Some(block),
            times: Times::new(segment_times, dts),
            cmd_type: ES_OUT_PRIVATE_COMMAND_SEND,
        }
    }

    /// Returns the associated fake ES identifier value.
    pub fn es_id(&self) -> usize {
        self.p_fakeid.es_identifier()
    }
}

impl AbstractCommand for EsOutSendCommand {
    fn execute(&mut self) {
        if let Some(block) = self.p_block.take() {
            self.p_fakeid.send_data(block);
        }
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.p_fakeid.es_identifier())
    }
}

/// Command releasing/deleting an ES (`adaptive::EsOutDelCommand`).
pub struct EsOutDelCommand {
    p_fakeid: Arc<dyn AbstractFakeEsOutId>,
    times: Times,
    cmd_type: i32,
}

impl EsOutDelCommand {
    /// Creates a new ES deletion command.
    pub fn new(p_fakeid: Arc<dyn AbstractFakeEsOutId>) -> Self {
        Self {
            p_fakeid,
            times: Times::default(),
            cmd_type: ES_OUT_PRIVATE_COMMAND_DEL,
        }
    }

    /// Returns the associated fake ES identifier value.
    pub fn es_id(&self) -> usize {
        self.p_fakeid.es_identifier()
    }
}

impl AbstractCommand for EsOutDelCommand {
    fn execute(&mut self) {
        self.p_fakeid.release();
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.p_fakeid.es_identifier())
    }
}

/// Command creating/adding an ES (`adaptive::EsOutAddCommand`).
pub struct EsOutAddCommand {
    p_fakeid: Arc<dyn AbstractFakeEsOutId>,
    times: Times,
    cmd_type: i32,
}

impl EsOutAddCommand {
    /// Creates a new ES addition command.
    pub fn new(p_fakeid: Arc<dyn AbstractFakeEsOutId>) -> Self {
        Self {
            p_fakeid,
            times: Times::default(),
            cmd_type: ES_OUT_PRIVATE_COMMAND_ADD,
        }
    }

    /// Returns the associated fake ES identifier value.
    pub fn es_id(&self) -> usize {
        self.p_fakeid.es_identifier()
    }
}

impl AbstractCommand for EsOutAddCommand {
    fn execute(&mut self) {
        self.p_fakeid.create();
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.p_fakeid.es_identifier())
    }
}

/// Command updating group PCR (`adaptive::EsOutControlPCRCommand`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsOutControlPCRCommand {
    group: i32,
    times: Times,
    cmd_type: i32,
}

impl EsOutControlPCRCommand {
    /// Creates a new group PCR control command.
    pub const fn new(group: i32, segment_times: SegmentTimes, pcr: VlcTick) -> Self {
        Self {
            group,
            times: Times::new(segment_times, pcr),
            cmd_type: ES_OUT_SET_GROUP_PCR,
        }
    }

    /// Returns the ES group number.
    pub const fn group(&self) -> i32 {
        self.group
    }
}

impl AbstractCommand for EsOutControlPCRCommand {
    fn execute(&mut self) {
        // PCR pacing is handled by queue barrier processing.
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }
}

/// Command representing ES output destruction (`adaptive::EsOutDestroyCommand`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsOutDestroyCommand {
    times: Times,
}

impl EsOutDestroyCommand {
    /// Creates a new destroy command.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AbstractCommand for EsOutDestroyCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_DESTROY
    }
}

/// Command representing PCR reset / discontinuity (`adaptive::EsOutControlResetPCRCommand`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsOutControlResetPCRCommand {
    times: Times,
}

impl EsOutControlResetPCRCommand {
    /// Creates a new discontinuity / PCR reset command.
    pub fn new() -> Self {
        Self::default()
    }
}

impl AbstractCommand for EsOutControlResetPCRCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_DISCONTINUITY
    }
}

/// Command delivering group metadata (`adaptive::EsOutMetaCommand`).
pub struct EsOutMetaCommand {
    out: Arc<dyn AbstractFakeEsOut>,
    group: i32,
    p_meta: VlcMeta,
    times: Times,
    cmd_type: i32,
}

impl EsOutMetaCommand {
    /// Creates a new metadata command for `group`.
    pub fn new(out: Arc<dyn AbstractFakeEsOut>, group: i32, meta: VlcMeta) -> Self {
        Self {
            out,
            group,
            p_meta: meta,
            times: Times::default(),
            cmd_type: ES_OUT_SET_GROUP_META,
        }
    }

    /// Returns the ES group number.
    pub const fn group(&self) -> i32 {
        self.group
    }
}

impl AbstractCommand for EsOutMetaCommand {
    fn execute(&mut self) {
        self.out.send_meta(self.group, &self.p_meta);
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }
}

/// Command notifying that a milestone was reached (`adaptive::EsOutMilestoneCommand`).
pub struct EsOutMilestoneCommand {
    out: Arc<dyn AbstractFakeEsOut>,
    times: Times,
    cmd_type: i32,
}

impl EsOutMilestoneCommand {
    /// Creates a new milestone command.
    pub fn new(out: Arc<dyn AbstractFakeEsOut>) -> Self {
        Self {
            out,
            times: Times::default(),
            cmd_type: ES_OUT_PRIVATE_COMMAND_MILESTONE,
        }
    }
}

impl AbstractCommand for EsOutMilestoneCommand {
    fn execute(&mut self) {
        self.out.milestone_reached();
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }
}

/// Command updating segment media buffering progress (`adaptive::EsOutMediaProgressCommand`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsOutMediaProgressCommand {
    times: Times,
    cmd_type: i32,
}

impl EsOutMediaProgressCommand {
    /// Creates a new media progress command from `segment_times`.
    pub const fn new(segment_times: SegmentTimes) -> Self {
        Self {
            times: Times::new(segment_times, VLC_TICK_INVALID),
            cmd_type: ES_OUT_PRIVATE_COMMAND_PROGRESS,
        }
    }
}

impl AbstractCommand for EsOutMediaProgressCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> i32 {
        self.cmd_type
    }
}

/// Factory interface for constructing or filtering commands (`adaptive::CommandsFactory`).
pub trait CommandsFactory: Send + Sync {
    fn create_es_out_send_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
        times: SegmentTimes,
        block: VlcFrame,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutSendCommand::new(id, times, block))
    }

    fn create_es_out_del_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutDelCommand::new(id))
    }

    fn create_es_out_add_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutAddCommand::new(id))
    }

    fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        times: SegmentTimes,
        pcr: VlcTick,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutControlPCRCommand::new(group, times, pcr))
    }

    fn create_es_out_control_reset_pcr_command(&self) -> Box<dyn AbstractCommand> {
        Box::new(EsOutControlResetPCRCommand::new())
    }

    fn create_es_out_destroy_command(&self) -> Box<dyn AbstractCommand> {
        Box::new(EsOutDestroyCommand::new())
    }

    fn create_es_out_meta_command(
        &self,
        out: Arc<dyn AbstractFakeEsOut>,
        group: i32,
        meta: &VlcMeta,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMetaCommand::new(out, group, meta.clone()))
    }

    fn create_es_out_milestone_command(
        &self,
        out: Arc<dyn AbstractFakeEsOut>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMilestoneCommand::new(out))
    }

    fn create_es_out_media_progress_command(
        &self,
        times: SegmentTimes,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMediaProgressCommand::new(times))
    }
}

/// Default implementation of [`CommandsFactory`].
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultCommandsFactory;

impl CommandsFactory for DefaultCommandsFactory {}

/// Sequenced command queue entry (`adaptive::Queueentry`).
pub type QueueEntry = (u64, Box<dyn AbstractCommand>);

/// Abstract commands queue interface (`adaptive::AbstractCommandsQueue`).
pub trait AbstractCommandsQueue: Send {
    fn schedule(&mut self, command: Box<dyn AbstractCommand>, es_type: EsType);
    fn process(&mut self, barrier: Times) -> Times;
    fn abort(&mut self, b_reset: bool);
    fn commit(&mut self);
    fn is_empty(&self) -> bool;
    fn set_drop(&mut self, b: bool);
    fn set_draining(&mut self);
    fn set_eof(&mut self, b: bool);
    fn is_draining(&self) -> bool;
    fn is_eof(&self) -> bool;
    fn get_demuxed_amount(&self, from: Times) -> Times;
    fn get_demuxed_media_amount(&self, from: &Times) -> Times;
    fn get_buffering_level(&self) -> Times;
    fn get_first_times(&self) -> Times;
    fn get_pcr(&self) -> Times;
}

/// Ordered command queue synchronizing ES creation, data delivery, and PCR pacing
/// (`adaptive::CommandsQueue`).
pub struct CommandsQueue {
    b_draining: bool,
    b_drop: bool,
    b_eof: bool,
    incoming: VecDeque<QueueEntry>,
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

/// Upstream `compareCommands` predicate: returns `true` iff `a` should precede `b`.
fn compare_commands_before(a: &QueueEntry, b: &QueueEntry) -> bool {
    let ta = a.1.get_times().continuous;
    let tb = b.1.get_times().continuous;

    if ta == tb {
        // Reorder the initial clock PCR setting (PCR0 DTS0 PCR0 DTS1 PCR1)
        // so it appears after the block, avoiding it not being output.
        if a.1.get_type() == ES_OUT_SET_GROUP_PCR
            && b.1.get_type() == ES_OUT_PRIVATE_COMMAND_SEND
            && a.0 < b.0
        {
            return false;
        }
        a.0 < b.0
    } else if ta == VLC_TICK_INVALID || tb == VLC_TICK_INVALID {
        a.0 < b.0
    } else {
        ta < tb
    }
}

/// Stable merge sort matching `std::list::sort(compareCommands)` even when
/// `VLC_TICK_INVALID` entries make the predicate non-transitive across runs.
fn merge_sort_entries(items: Vec<QueueEntry>) -> Vec<QueueEntry> {
    let len = items.len();
    if len <= 1 {
        return items;
    }
    let mid = len / 2;
    let mut iter = items.into_iter();
    let left_raw: Vec<QueueEntry> = iter.by_ref().take(mid).collect();
    let right_raw: Vec<QueueEntry> = iter.collect();

    let mut left = merge_sort_entries(left_raw).into_iter().peekable();
    let mut right = merge_sort_entries(right_raw).into_iter().peekable();
    let mut merged = Vec::with_capacity(len);

    loop {
        let take_left = match (left.peek(), right.peek()) {
            (Some(l), Some(r)) => !compare_commands_before(r, l),
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => break,
        };
        if take_left {
            if let Some(item) = left.next() {
                merged.push(item);
            }
        } else if let Some(item) = right.next() {
            merged.push(item);
        }
    }

    merged
}

impl CommandsQueue {
    /// Creates an empty `CommandsQueue`.
    pub fn new() -> Self {
        Self {
            b_draining: false,
            b_drop: false,
            b_eof: false,
            incoming: VecDeque::new(),
            commands: VecDeque::new(),
            bufferinglevel_media: SegmentTimes::default(),
            bufferinglevel: Times::default(),
            pcr: Times::default(),
            nextsequence: 0,
        }
    }

    fn locked_commit(&mut self) {
        if self.incoming.is_empty() {
            return;
        }
        let unsorted: Vec<QueueEntry> = self.incoming.drain(..).collect();
        let sorted = merge_sort_entries(unsorted);
        self.commands.extend(sorted);
    }

    fn locked_set_draining(&mut self) {
        self.locked_commit();
        self.b_draining = !self.commands.is_empty();
    }
}

impl AbstractCommandsQueue for CommandsQueue {
    fn schedule(&mut self, command: Box<dyn AbstractCommand>, _es_type: EsType) {
        if self.b_drop {
            return;
        }

        let cmd_type = command.get_type();
        if cmd_type == ES_OUT_PRIVATE_COMMAND_PROGRESS {
            self.bufferinglevel_media = command.get_times().segment;
            return;
        }

        if cmd_type == ES_OUT_SET_GROUP_PCR {
            let cmd_times = *command.get_times();
            if cmd_times.continuous != VLC_TICK_INVALID {
                self.bufferinglevel = cmd_times;
                self.locked_commit();
            } else {
                // Try to use the reordered/committed tail when the PCR was invalid.
                self.locked_commit();
                if let Some(back) = self.commands.back() {
                    let back_times = *back.1.get_times();
                    if back_times.continuous != VLC_TICK_INVALID {
                        self.bufferinglevel = back_times;
                    }
                }
            }
            let seq = self.nextsequence;
            self.nextsequence = self.nextsequence.wrapping_add(1);
            self.commands.push_back((seq, command));
        } else {
            let seq = self.nextsequence;
            self.nextsequence = self.nextsequence.wrapping_add(1);
            self.incoming.push_back((seq, command));
        }
    }

    fn process(&mut self, barrier: Times) -> Times {
        let mut lastdts = barrier;
        let mut disabled_esids: BTreeSet<usize> = BTreeSet::new();
        let mut b_datasent = false;

        let mut output: VecDeque<QueueEntry> = VecDeque::new();
        let mut in_queue = std::mem::take(&mut self.commands);

        while let Some(front) = in_queue.front() {
            let cmd_type = front.1.get_type();

            if cmd_type == ES_OUT_PRIVATE_COMMAND_DEL && b_datasent {
                break;
            }
            if cmd_type == ES_OUT_PRIVATE_COMMAND_DISCONTINUITY && b_datasent {
                break;
            }
            if cmd_type == ES_OUT_SET_GROUP_PCR
                && front.1.get_times().continuous > barrier.continuous
            {
                break;
            }

            let entry = match in_queue.pop_front() {
                Some(e) => e,
                None => break,
            };
            b_datasent = true;

            if entry.1.get_type() == ES_OUT_PRIVATE_COMMAND_SEND {
                let id = entry.1.es_identifier().unwrap_or(0);
                let continuous = entry.1.get_times().continuous;

                if continuous > barrier.continuous {
                    // Ensure no more non-dated packets for that ES are sent
                    // since we know data is already above the barrier.
                    disabled_esids.insert(id);
                    self.commands.push_back(entry);
                } else if continuous == VLC_TICK_INVALID {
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

        // Push remaining commands back if we broke early above.
        self.commands.append(&mut in_queue);

        if self.commands.is_empty() && self.b_draining {
            self.b_draining = false;
        }

        while let Some((_, mut command)) = output.pop_front() {
            if command.get_type() == ES_OUT_PRIVATE_COMMAND_SEND {
                let times = *command.get_times();
                if times.continuous != VLC_TICK_INVALID {
                    lastdts = times;
                }
            }
            command.execute();
        }

        self.pcr = lastdts;
        lastdts
    }

    fn abort(&mut self, b_reset: bool) {
        self.incoming.clear();
        self.commands.clear();

        if b_reset {
            self.bufferinglevel = Times::default();
            self.bufferinglevel_media = SegmentTimes::default();
            self.pcr = Times::default();
            self.b_draining = false;
            self.b_eof = false;
        }
    }

    fn commit(&mut self) {
        self.locked_commit();
    }

    fn is_empty(&self) -> bool {
        self.commands.is_empty() && self.incoming.is_empty()
    }

    fn set_drop(&mut self, b: bool) {
        self.b_drop = b;
    }

    fn set_draining(&mut self) {
        self.locked_set_draining();
    }

    fn set_eof(&mut self, b: bool) {
        self.b_eof = b;
        if self.b_eof {
            self.set_draining();
        } else {
            self.b_draining = false;
        }
    }

    fn is_draining(&self) -> bool {
        self.b_draining
    }

    fn is_eof(&self) -> bool {
        self.b_eof
    }

    fn get_demuxed_amount(&self, from: Times) -> Times {
        let bufferingstart = self.get_first_times();
        if self.bufferinglevel.continuous == VLC_TICK_INVALID
            || bufferingstart.continuous == VLC_TICK_INVALID
            || from.continuous == VLC_TICK_INVALID
            || from.continuous > self.bufferinglevel.continuous
        {
            return Times::new(SegmentTimes::new(0, 0, VLC_TICK_INVALID), 0);
        }

        let mut t = self.bufferinglevel;
        t.offset_by(from.continuous.saturating_neg());
        t
    }

    fn get_demuxed_media_amount(&self, from: &Times) -> Times {
        if from.continuous == VLC_TICK_INVALID
            || self.bufferinglevel_media.media == VLC_TICK_INVALID
            || from.segment.media > self.bufferinglevel_media.media
        {
            return Times::new(SegmentTimes::new(0, 0, VLC_TICK_INVALID), 0);
        }

        let mut t = *from;
        let delta = self
            .bufferinglevel_media
            .media
            .saturating_sub(from.segment.media)
            .saturating_sub(from.segment.media);
        t.offset_by(delta);
        t
    }

    fn get_buffering_level(&self) -> Times {
        self.bufferinglevel
    }

    fn get_first_times(&self) -> Times {
        let mut first = self.pcr;
        for (_, cmd) in &self.commands {
            let times = *cmd.get_times();
            if times.continuous != VLC_TICK_INVALID {
                if times.continuous < first.continuous || first.continuous == VLC_TICK_INVALID {
                    first = times;
                }
                break;
            }
        }
        first
    }

    fn get_pcr(&self) -> Times {
        self.pcr
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockEsId {
        id: usize,
        es_type: EsType,
        events: Mutex<Vec<String>>,
    }

    impl MockEsId {
        fn new(id: usize, es_type: EsType) -> Arc<Self> {
            Arc::new(Self {
                id,
                es_type,
                events: Mutex::new(Vec::new()),
            })
        }

        fn take_events(&self) -> Vec<String> {
            let mut guard = self.events.lock().unwrap();
            std::mem::take(&mut *guard)
        }
    }

    impl AbstractFakeEsOutId for MockEsId {
        fn create(&self) {
            self.events.lock().unwrap().push(format!("create:{}", self.id));
        }

        fn release(&self) {
            self.events.lock().unwrap().push(format!("release:{}", self.id));
        }

        fn send_data(&self, block: VlcFrame) {
            self.events
                .lock()
                .unwrap()
                .push(format!("send:{}:dts={}", self.id, block.dts));
        }

        fn es_type(&self) -> EsType {
            self.es_type
        }

        fn es_identifier(&self) -> usize {
            self.id
        }
    }

    struct MockEsOut {
        events: Mutex<Vec<String>>,
    }

    impl MockEsOut {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                events: Mutex::new(Vec::new()),
            })
        }

        fn take_events(&self) -> Vec<String> {
            let mut guard = self.events.lock().unwrap();
            std::mem::take(&mut *guard)
        }
    }

    impl AbstractFakeEsOut for MockEsOut {
        fn milestone_reached(&self) {
            self.events.lock().unwrap().push("milestone".to_string());
        }

        fn send_meta(&self, group: i32, meta: &VlcMeta) {
            let title = meta.get("title").unwrap_or("");
            self.events
                .lock()
                .unwrap()
                .push(format!("meta:{group}:{title}"));
        }
    }

    fn make_frame(dts: VlcTick) -> VlcFrame {
        let mut f = VlcFrame::new(vec![1, 2, 3]);
        f.dts = dts;
        f.pts = dts;
        f
    }

    #[test]
    fn schedule_commit_and_process_orders_by_dts_and_respects_barrier() {
        let factory = DefaultCommandsFactory;
        let mut queue = CommandsQueue::new();
        let es1 = MockEsId::new(1, EsType::Video);

        let add = factory.create_es_out_add_command(es1.clone());
        let s200 = factory.create_es_out_send_command(
            es1.clone(),
            SegmentTimes::new(200, 200, VLC_TICK_INVALID),
            make_frame(200),
        );
        let s100 = factory.create_es_out_send_command(
            es1.clone(),
            SegmentTimes::new(100, 100, VLC_TICK_INVALID),
            make_frame(100),
        );
        let pcr = factory.create_es_out_control_pcr_command(
            0,
            SegmentTimes::new(200, 200, VLC_TICK_INVALID),
            200,
        );

        queue.schedule(add, EsType::Video);
        queue.schedule(s200, EsType::Video);
        queue.schedule(s100, EsType::Video);
        queue.schedule(pcr, EsType::Other);

        assert_eq!(queue.get_buffering_level().continuous, 200);
        assert_eq!(queue.get_first_times().continuous, 100);

        // Process up to barrier 150: Add + Send(100) execute; Send(200) + PCR(200) remain.
        let pcr_out = queue.process(Times::new(SegmentTimes::default(), 150));
        assert_eq!(pcr_out.continuous, 100);
        assert_eq!(es1.take_events(), vec!["create:1", "send:1:dts=100"]);
        assert!(!queue.is_empty());

        // Process up to barrier 250: Send(200) + PCR(200) execute.
        let pcr_out2 = queue.process(Times::new(SegmentTimes::default(), 250));
        assert_eq!(pcr_out2.continuous, 200);
        assert_eq!(es1.take_events(), vec!["send:1:dts=200"]);
        assert!(queue.is_empty());
    }

    #[test]
    fn non_dated_packets_are_gated_once_es_exceeds_barrier() {
        let factory = DefaultCommandsFactory;
        let mut queue = CommandsQueue::new();
        let es1 = MockEsId::new(10, EsType::Audio);
        let es2 = MockEsId::new(20, EsType::Video);

        // es1 has a packet above barrier 100, then a non-dated packet.
        queue.schedule(
            factory.create_es_out_send_command(
                es1.clone(),
                SegmentTimes::default(),
                make_frame(150),
            ),
            EsType::Audio,
        );
        queue.schedule(
            factory.create_es_out_send_command(
                es1.clone(),
                SegmentTimes::default(),
                make_frame(VLC_TICK_INVALID),
            ),
            EsType::Audio,
        );
        // es2 only has a non-dated packet, so it is NOT disabled and executes.
        queue.schedule(
            factory.create_es_out_send_command(
                es2.clone(),
                SegmentTimes::default(),
                make_frame(VLC_TICK_INVALID),
            ),
            EsType::Video,
        );
        queue.commit();

        queue.process(Times::new(SegmentTimes::default(), 100));
        assert!(es1.take_events().is_empty());
        assert_eq!(es2.take_events(), vec!["send:20:dts=0"]);

        // Now advance barrier past 150; es1's packet + trailing non-dated packet both flush.
        queue.process(Times::new(SegmentTimes::default(), 200));
        assert_eq!(
            es1.take_events(),
            vec!["send:10:dts=150", "send:10:dts=0"]
        );
    }

    #[test]
    fn drop_progress_eof_draining_and_abort_reset_behave_accurately() {
        let factory = DefaultCommandsFactory;
        let mut queue = CommandsQueue::new();
        let out = MockEsOut::new();

        // Progress command updates media buffering level immediately without queuing.
        queue.schedule(
            factory.create_es_out_media_progress_command(SegmentTimes::new(10, 500, 500)),
            EsType::Other,
        );
        assert!(queue.is_empty());

        let demuxed_media = queue.get_demuxed_media_amount(&Times::new(
            SegmentTimes::new(10, 100, VLC_TICK_INVALID),
            100,
        ));
        assert_eq!(demuxed_media.segment.media, 400);

        // Drop mode discards scheduled commands.
        queue.set_drop(true);
        queue.schedule(factory.create_es_out_milestone_command(out.clone()), EsType::Other);
        assert!(queue.is_empty());
        queue.set_drop(false);

        // EOF commits incoming and sets draining when non-empty.
        let mut meta = VlcMeta::new();
        meta.set("title", "StreamA");
        queue.schedule(factory.create_es_out_meta_command(out.clone(), 1, &meta), EsType::Other);
        queue.schedule(factory.create_es_out_milestone_command(out.clone()), EsType::Other);
        queue.set_eof(true);
        assert!(queue.is_eof());
        assert!(queue.is_draining());

        queue.process(Times::new(SegmentTimes::default(), 1000));
        assert!(!queue.is_draining());
        assert_eq!(out.take_events(), vec!["meta:1:StreamA", "milestone"]);

        queue.abort(true);
        assert!(!queue.is_eof());
        assert_eq!(queue.get_pcr().continuous, VLC_TICK_INVALID);
        assert_eq!(queue.get_buffering_level().continuous, VLC_TICK_INVALID);
    }

    #[test]
    fn get_demuxed_amount_and_del_discontinuity_breaks_work() {
        let factory = DefaultCommandsFactory;
        let mut queue = CommandsQueue::new();
        let es1 = MockEsId::new(7, EsType::Video);

        queue.schedule(
            factory.create_es_out_send_command(
                es1.clone(),
                SegmentTimes::new(100, 100, VLC_TICK_INVALID),
                make_frame(100),
            ),
            EsType::Video,
        );
        queue.schedule(factory.create_es_out_del_command(es1.clone()), EsType::Video);
        queue.schedule(
            factory.create_es_out_control_pcr_command(
                0,
                SegmentTimes::new(400, 400, VLC_TICK_INVALID),
                400,
            ),
            EsType::Other,
        );

        let amount = queue.get_demuxed_amount(Times::new(SegmentTimes::default(), 100));
        assert_eq!(amount.continuous, 300);

        // Process sends frame 100, then breaks at ES_OUT_PRIVATE_COMMAND_DEL because data was sent.
        queue.process(Times::new(SegmentTimes::default(), 500));
        assert_eq!(es1.take_events(), vec!["send:7:dts=100"]);
        assert!(!queue.is_empty());

        // Next process call executes the DEL command (b_datasent is false at start of loop).
        queue.process(Times::new(SegmentTimes::default(), 500));
        assert_eq!(es1.take_events(), vec!["release:7"]);
        assert!(queue.is_empty());
    }
}
