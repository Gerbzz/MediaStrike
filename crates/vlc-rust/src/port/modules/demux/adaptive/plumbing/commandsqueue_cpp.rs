//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/CommandsQueue.cpp`
//! (and its paired header definitions from `CommandsQueue.hpp`, `Time.hpp`, and `FakeESOutID.hpp`).
//!
//! Copyright © 2015 VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use crate::prelude::*;

/// `ES_OUT_SET_GROUP_PCR` from `include/vlc_es_out.h`.
pub const ES_OUT_SET_GROUP_PCR: i32 = 9;
/// `ES_OUT_SET_GROUP_META` from `include/vlc_es_out.h`.
pub const ES_OUT_SET_GROUP_META: i32 = 13;
/// `ES_OUT_PRIVATE_START` from `include/vlc_es_out.h`.
pub const ES_OUT_PRIVATE_START: i32 = 0x10000;

/// Private adaptive ES output command identifiers (`CommandsQueue.cpp`).
pub const ES_OUT_PRIVATE_COMMAND_ADD: i32 = ES_OUT_PRIVATE_START;
pub const ES_OUT_PRIVATE_COMMAND_DEL: i32 = ES_OUT_PRIVATE_START + 1;
pub const ES_OUT_PRIVATE_COMMAND_DESTROY: i32 = ES_OUT_PRIVATE_START + 2;
pub const ES_OUT_PRIVATE_COMMAND_SEND: i32 = ES_OUT_PRIVATE_START + 3;
pub const ES_OUT_PRIVATE_COMMAND_DISCONTINUITY: i32 = ES_OUT_PRIVATE_START + 4;
pub const ES_OUT_PRIVATE_COMMAND_MILESTONE: i32 = ES_OUT_PRIVATE_START + 5;
pub const ES_OUT_PRIVATE_COMMAND_PROGRESS: i32 = ES_OUT_PRIVATE_START + 6;

/// Elementary stream category for adaptive scheduling (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

/// Segment timestamps (`adaptive::SegmentTimes` from `Time.hpp`).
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
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self {
            demux,
            media,
            display,
        }
    }

    pub const fn from_demux_media(demux: VlcTick, media: VlcTick) -> Self {
        Self {
            demux,
            media,
            display: VLC_TICK_INVALID,
        }
    }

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

/// Continuous + segment timestamp pair (`adaptive::Times` from `Time.hpp`).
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
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            continuous,
            segment,
        }
    }

    pub fn offset_by(&mut self, v: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(v);
        }
        self.segment.offset_by(v);
    }
}

/// Interface mirroring `adaptive::AbstractFakeESOutID`.
pub trait FakeEsOutId: Send + Sync {
    /// Stable stream identifier used to track non-dated packets per ES.
    fn es_identifier(&self) -> usize;
    fn create(&self);
    fn release(&self);
    fn send_data(&self, block: VlcFrame);
    fn es_type(&self) -> EsType;
}

/// Interface mirroring `adaptive::AbstractFakeEsOut`.
pub trait FakeEsOut: Send + Sync {
    fn milestone_reached(&self);
    fn send_meta(&self, group: i32, meta: &VlcMeta);
}

/// Base interface mirroring `adaptive::AbstractCommand`.
pub trait Command: Send {
    fn execute(&mut self);
    fn times(&self) -> &Times;
    fn command_type(&self) -> i32;

    /// Returns the ES identifier if this is an `EsOutSendCommand` (or fake-ES command).
    fn es_identifier(&self) -> Option<usize> {
        None
    }
}

/// Command to send a media block (`adaptive::EsOutSendCommand`).
pub struct EsOutSendCommand {
    fake_id: Arc<dyn FakeEsOutId>,
    times: Times,
    block: Option<VlcFrame>,
}

impl EsOutSendCommand {
    pub fn new(fake_id: Arc<dyn FakeEsOutId>, t: SegmentTimes, block: VlcFrame) -> Self {
        let dts = block.dts;
        Self {
            fake_id,
            times: Times::new(t, dts),
            block: Some(block),
        }
    }
}

impl Command for EsOutSendCommand {
    fn execute(&mut self) {
        if let Some(block) = self.block.take() {
            self.fake_id.send_data(block);
        }
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_SEND
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command to delete/release an ES (`adaptive::EsOutDelCommand`).
pub struct EsOutDelCommand {
    fake_id: Arc<dyn FakeEsOutId>,
    times: Times,
}

impl EsOutDelCommand {
    pub fn new(fake_id: Arc<dyn FakeEsOutId>) -> Self {
        Self {
            fake_id,
            times: Times::default(),
        }
    }
}

impl Command for EsOutDelCommand {
    fn execute(&mut self) {
        self.fake_id.release();
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_DEL
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command to create/add an ES (`adaptive::EsOutAddCommand`).
pub struct EsOutAddCommand {
    fake_id: Arc<dyn FakeEsOutId>,
    times: Times,
}

impl EsOutAddCommand {
    pub fn new(fake_id: Arc<dyn FakeEsOutId>) -> Self {
        Self {
            fake_id,
            times: Times::default(),
        }
    }
}

impl Command for EsOutAddCommand {
    fn execute(&mut self) {
        // Create the real ES on the adaptive demux.
        self.fake_id.create();
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_ADD
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command setting group PCR (`adaptive::EsOutControlPCRCommand`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsOutControlPcrCommand {
    pub group: i32,
    times: Times,
}

#[allow(non_camel_case_types)]
pub type EsOutControlPCRCommand = EsOutControlPcrCommand;

impl EsOutControlPcrCommand {
    pub fn new(group: i32, t: SegmentTimes, pcr: VlcTick) -> Self {
        Self {
            group,
            times: Times::new(t, pcr),
        }
    }
}

impl Command for EsOutControlPcrCommand {
    fn execute(&mut self) {
        // do nothing here
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_SET_GROUP_PCR
    }
}

/// Command marking ES out destruction (`adaptive::EsOutDestroyCommand`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EsOutDestroyCommand {
    times: Times,
}

impl EsOutDestroyCommand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Command for EsOutDestroyCommand {
    fn execute(&mut self) {}

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_DESTROY
    }
}

/// Command signaling PCR discontinuity reset (`adaptive::EsOutControlResetPCRCommand`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct EsOutControlResetPcrCommand {
    times: Times,
}

#[allow(non_camel_case_types)]
pub type EsOutControlResetPCRCommand = EsOutControlResetPcrCommand;

impl EsOutControlResetPcrCommand {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Command for EsOutControlResetPcrCommand {
    fn execute(&mut self) {}

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_DISCONTINUITY
    }
}

/// Command dispatching group metadata (`adaptive::EsOutMetaCommand`).
pub struct EsOutMetaCommand {
    out: Arc<dyn FakeEsOut>,
    pub group: i32,
    meta: VlcMeta,
    times: Times,
}

impl EsOutMetaCommand {
    pub fn new(out: Arc<dyn FakeEsOut>, group: i32, meta: VlcMeta) -> Self {
        Self {
            out,
            group,
            meta,
            times: Times::default(),
        }
    }
}

impl Command for EsOutMetaCommand {
    fn execute(&mut self) {
        self.out.send_meta(self.group, &self.meta);
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_SET_GROUP_META
    }
}

/// Command notifying that a playback milestone was reached (`adaptive::EsOutMilestoneCommand`).
pub struct EsOutMilestoneCommand {
    out: Arc<dyn FakeEsOut>,
    times: Times,
}

impl EsOutMilestoneCommand {
    pub fn new(out: Arc<dyn FakeEsOut>) -> Self {
        Self {
            out,
            times: Times::default(),
        }
    }
}

impl Command for EsOutMilestoneCommand {
    fn execute(&mut self) {
        self.out.milestone_reached();
    }

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_MILESTONE
    }
}

/// Command reporting segment media buffering progress (`adaptive::EsOutMediaProgressCommand`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsOutMediaProgressCommand {
    times: Times,
}

impl EsOutMediaProgressCommand {
    pub fn new(t: SegmentTimes) -> Self {
        Self {
            times: Times::new(t, VLC_TICK_INVALID),
        }
    }
}

impl Command for EsOutMediaProgressCommand {
    fn execute(&mut self) {}

    fn times(&self) -> &Times {
        &self.times
    }

    fn command_type(&self) -> i32 {
        ES_OUT_PRIVATE_COMMAND_PROGRESS
    }
}

/// Default command factory (`adaptive::CommandsFactory`).
#[derive(Debug, Default, Copy, Clone)]
pub struct CommandsFactory;

impl CommandsFactory {
    pub fn new() -> Self {
        Self
    }

    pub fn create_es_out_send_command(
        &self,
        id: Arc<dyn FakeEsOutId>,
        t: SegmentTimes,
        block: VlcFrame,
    ) -> EsOutSendCommand {
        EsOutSendCommand::new(id, t, block)
    }

    pub fn create_es_out_del_command(&self, id: Arc<dyn FakeEsOutId>) -> EsOutDelCommand {
        EsOutDelCommand::new(id)
    }

    pub fn create_es_out_add_command(&self, id: Arc<dyn FakeEsOutId>) -> EsOutAddCommand {
        EsOutAddCommand::new(id)
    }

    pub fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        t: SegmentTimes,
        pcr: VlcTick,
    ) -> EsOutControlPcrCommand {
        EsOutControlPcrCommand::new(group, t, pcr)
    }

    pub fn create_es_out_destroy_command(&self) -> EsOutDestroyCommand {
        EsOutDestroyCommand::new()
    }

    pub fn create_es_out_control_reset_pcr_command(&self) -> EsOutControlResetPcrCommand {
        EsOutControlResetPcrCommand::new()
    }

    pub fn create_es_out_meta_command(
        &self,
        out: Arc<dyn FakeEsOut>,
        group: i32,
        meta: &VlcMeta,
    ) -> EsOutMetaCommand {
        EsOutMetaCommand::new(out, group, meta.clone())
    }

    pub fn create_es_out_milestone_command(
        &self,
        out: Arc<dyn FakeEsOut>,
    ) -> EsOutMilestoneCommand {
        EsOutMilestoneCommand::new(out)
    }

    pub fn create_es_out_media_progress_command(
        &self,
        t: SegmentTimes,
    ) -> EsOutMediaProgressCommand {
        EsOutMediaProgressCommand::new(t)
    }
}

/// Sequenced command queue entry (`adaptive::Queueentry`).
pub struct QueueEntry {
    pub sequence: u64,
    pub command: Box<dyn Command>,
}

/// Abstract queue interface (`adaptive::AbstractCommandsQueue`).
pub trait AbstractCommandsQueue {
    fn schedule(&mut self, command: Box<dyn Command>, es_type: EsType);
    fn process(&mut self, barrier: Times) -> Times;
    fn abort(&mut self, reset: bool);
    fn commit(&mut self);
    fn is_empty(&self) -> bool;
    fn set_drop(&mut self, drop: bool);
    fn set_draining(&mut self);
    fn set_eof(&mut self, eof: bool);
    fn is_draining(&self) -> bool;
    fn is_eof(&self) -> bool;
    fn get_demuxed_amount(&self, from: Times) -> Times;
    fn get_demuxed_media_amount(&self, from: &Times) -> Times;
    fn get_buffering_level(&self) -> Times;
    fn get_first_times(&self) -> Times;
    fn get_pcr(&self) -> Times;
}

/// Comparator matching upstream `compareCommands` in `CommandsQueue.cpp`.
fn compare_commands(a: &QueueEntry, b: &QueueEntry) -> bool {
    let ta = a.command.times().continuous;
    let tb = b.command.times().continuous;
    if ta == tb {
        // Reorder the initial clock PCR setting PCR0 DTS0 PCR0 DTS1 PCR1
        // so it appears after the block, avoiding it not being output.
        if a.command.command_type() == ES_OUT_SET_GROUP_PCR
            && b.command.command_type() == ES_OUT_PRIVATE_COMMAND_SEND
            && a.sequence < b.sequence
        {
            return false;
        }
        a.sequence < b.sequence
    } else if ta == VLC_TICK_INVALID || tb == VLC_TICK_INVALID {
        a.sequence < b.sequence
    } else {
        ta < tb
    }
}

/// Stable merge sort mirroring `std::list::sort(compareCommands)` so mixed
/// `VLC_TICK_INVALID` and dated entries preserve exact upstream ordering.
fn merge_sort_entries(entries: &mut Vec<QueueEntry>) {
    let len = entries.len();
    if len <= 1 {
        return;
    }
    let mid = len / 2;
    let mut right = entries.split_off(mid);
    merge_sort_entries(entries);
    merge_sort_entries(&mut right);

    let left = std::mem::take(entries);
    entries.reserve(left.len() + right.len());

    let mut li = left.into_iter().peekable();
    let mut ri = right.into_iter().peekable();

    while let (Some(l), Some(r)) = (li.peek(), ri.peek()) {
        if compare_commands(r, l) {
            if let Some(item) = ri.next() {
                entries.push(item);
            }
        } else if let Some(item) = li.next() {
            entries.push(item);
        }
    }
    entries.extend(li);
    entries.extend(ri);
}

/// Ordered command queue (`adaptive::CommandsQueue`).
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

impl Drop for CommandsQueue {
    fn drop(&mut self) {
        self.abort(false);
    }
}

impl CommandsQueue {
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
        // Reorder all blocks by time between 2 PCRs and merge with main list.
        if !self.incoming.is_empty() {
            let mut batch: Vec<QueueEntry> = self.incoming.drain(..).collect();
            merge_sort_entries(&mut batch);
            self.commands.extend(batch);
        }
    }

    fn locked_set_draining(&mut self) {
        self.locked_commit();
        self.b_draining = !self.commands.is_empty();
    }

    pub fn schedule(&mut self, command: Box<dyn Command>, _es_type: EsType) {
        if self.b_drop {
            drop(command);
        } else if command.command_type() == ES_OUT_PRIVATE_COMMAND_PROGRESS {
            self.bufferinglevel_media = command.times().segment;
            drop(command);
        } else if command.command_type() == ES_OUT_SET_GROUP_PCR {
            if command.times().continuous != VLC_TICK_INVALID {
                self.bufferinglevel = *command.times();
                self.locked_commit();
            } else {
                // Try to use the reordered/committed tail when the PCR was invalid.
                self.locked_commit();
                if let Some(back) = self.commands.back() {
                    if back.command.times().continuous != VLC_TICK_INVALID {
                        self.bufferinglevel = *back.command.times();
                    }
                }
            }
            let seq = self.nextsequence;
            self.nextsequence += 1;
            self.commands.push_back(QueueEntry {
                sequence: seq,
                command,
            });
        } else {
            let seq = self.nextsequence;
            self.nextsequence += 1;
            self.incoming.push_back(QueueEntry {
                sequence: seq,
                command,
            });
        }
    }

    pub fn process(&mut self, barrier: Times) -> Times {
        let mut lastdts = barrier;
        let mut disabled_esids: HashSet<usize> = HashSet::new();
        let mut b_datasent = false;

        // We need to filter the current commands list:
        // - return on discontinuity or delete events if data was already sent
        // - inspect packets until end or PCR matching barrier, because packets
        //   from multiple streams can arrive delayed (with intermediate PCRs)
        let mut output: VecDeque<QueueEntry> = VecDeque::new();
        let mut in_queue = std::mem::take(&mut self.commands);

        while let Some(entry_ref) = in_queue.front() {
            let cmd_type = entry_ref.command.command_type();
            let cmd_continuous = entry_ref.command.times().continuous;

            if cmd_type == ES_OUT_PRIVATE_COMMAND_DEL && b_datasent {
                break;
            }
            if cmd_type == ES_OUT_PRIVATE_COMMAND_DISCONTINUITY && b_datasent {
                break;
            }
            if cmd_type == ES_OUT_SET_GROUP_PCR && cmd_continuous > barrier.continuous {
                break;
            }

            let entry = match in_queue.pop_front() {
                Some(e) => e,
                None => break,
            };
            b_datasent = true;

            if cmd_type == ES_OUT_PRIVATE_COMMAND_SEND {
                // We need a stream identifier to send non-dated data following data for the same ES.
                let id = entry.command.es_identifier().unwrap_or(0);

                if cmd_continuous > barrier.continuous {
                    // Ensure no more non-dated data for that ES is sent
                    // since we're sure that data is above the barrier.
                    disabled_esids.insert(id);
                    self.commands.push_back(entry);
                } else if cmd_continuous == VLC_TICK_INVALID {
                    if !disabled_esids.contains(&id) {
                        output.push_back(entry);
                    } else {
                        self.commands.push_back(entry);
                    }
                } else {
                    // Falls below or at barrier, send.
                    output.push_back(entry);
                }
            } else {
                output.push_back(entry);
            }
        }

        // Push remaining entries if we broke out early above.
        self.commands.append(&mut in_queue);

        if self.commands.is_empty() && self.b_draining {
            self.b_draining = false;
        }

        // Now execute our selected commands.
        while let Some(mut entry) = output.pop_front() {
            if entry.command.command_type() == ES_OUT_PRIVATE_COMMAND_SEND {
                let times = *entry.command.times();
                if times.continuous != VLC_TICK_INVALID {
                    lastdts = times;
                }
            }
            entry.command.execute();
        }
        self.pcr = lastdts; // Warn: no PCR update until execution.

        lastdts
    }

    pub fn commit(&mut self) {
        self.locked_commit();
    }

    pub fn abort(&mut self, reset: bool) {
        self.commands.append(&mut self.incoming);
        while let Some(entry) = self.commands.pop_front() {
            drop(entry);
        }

        if reset {
            self.bufferinglevel = Times::default();
            self.bufferinglevel_media = SegmentTimes::default();
            self.pcr = Times::default();
            self.b_draining = false;
            self.b_eof = false;
        }
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty() && self.incoming.is_empty()
    }

    pub fn set_drop(&mut self, drop_flag: bool) {
        self.b_drop = drop_flag;
    }

    pub fn set_draining(&mut self) {
        self.locked_set_draining();
    }

    pub fn is_draining(&self) -> bool {
        self.b_draining
    }

    pub fn set_eof(&mut self, eof: bool) {
        self.b_eof = eof;
        if self.b_eof {
            self.set_draining();
        } else {
            self.b_draining = false;
        }
    }

    pub fn is_eof(&self) -> bool {
        self.b_eof
    }

    pub fn get_demuxed_amount(&self, from: Times) -> Times {
        let bufferingstart = self.get_first_times();
        if self.bufferinglevel.continuous == VLC_TICK_INVALID
            || bufferingstart.continuous == VLC_TICK_INVALID
            || from.continuous == VLC_TICK_INVALID
            || from.continuous > self.bufferinglevel.continuous
        {
            return Times::new(SegmentTimes::from_demux_media(0, 0), 0);
        }

        let mut t = self.bufferinglevel;
        t.offset_by(from.continuous.saturating_neg());
        t
    }

    pub fn get_demuxed_media_amount(&self, from: &Times) -> Times {
        if from.continuous == VLC_TICK_INVALID
            || self.bufferinglevel_media.media == VLC_TICK_INVALID
            || from.segment.media > self.bufferinglevel_media.media
        {
            return Times::new(SegmentTimes::from_demux_media(0, 0), 0);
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

    pub fn get_buffering_level(&self) -> Times {
        self.bufferinglevel
    }

    pub fn get_first_times(&self) -> Times {
        let mut first = self.pcr;
        for entry in &self.commands {
            let times = *entry.command.times();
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

impl AbstractCommandsQueue for CommandsQueue {
    fn schedule(&mut self, command: Box<dyn Command>, es_type: EsType) {
        CommandsQueue::schedule(self, command, es_type);
    }

    fn process(&mut self, barrier: Times) -> Times {
        CommandsQueue::process(self, barrier)
    }

    fn abort(&mut self, reset: bool) {
        CommandsQueue::abort(self, reset);
    }

    fn commit(&mut self) {
        CommandsQueue::commit(self);
    }

    fn is_empty(&self) -> bool {
        CommandsQueue::is_empty(self)
    }

    fn set_drop(&mut self, drop_flag: bool) {
        CommandsQueue::set_drop(self, drop_flag);
    }

    fn set_draining(&mut self) {
        CommandsQueue::set_draining(self);
    }

    fn set_eof(&mut self, eof: bool) {
        CommandsQueue::set_eof(self, eof);
    }

    fn is_draining(&self) -> bool {
        CommandsQueue::is_draining(self)
    }

    fn is_eof(&self) -> bool {
        CommandsQueue::is_eof(self)
    }

    fn get_demuxed_amount(&self, from: Times) -> Times {
        CommandsQueue::get_demuxed_amount(self, from)
    }

    fn get_demuxed_media_amount(&self, from: &Times) -> Times {
        CommandsQueue::get_demuxed_media_amount(self, from)
    }

    fn get_buffering_level(&self) -> Times {
        CommandsQueue::get_buffering_level(self)
    }

    fn get_first_times(&self) -> Times {
        CommandsQueue::get_first_times(self)
    }

    fn get_pcr(&self) -> Times {
        CommandsQueue::get_pcr(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockSink {
        events: Mutex<Vec<String>>,
    }

    impl MockSink {
        fn push(&self, event: String) {
            if let Ok(mut guard) = self.events.lock() {
                guard.push(event);
            }
        }

        fn take_events(&self) -> Vec<String> {
            self.events
                .lock()
                .map(|mut g| std::mem::take(&mut *g))
                .unwrap_or_default()
        }
    }

    struct MockEsId {
        id: usize,
        es_type: EsType,
        sink: Arc<MockSink>,
    }

    impl FakeEsOutId for MockEsId {
        fn es_identifier(&self) -> usize {
            self.id
        }

        fn create(&self) {
            self.sink.push(format!("create:{}", self.id));
        }

        fn release(&self) {
            self.sink.push(format!("release:{}", self.id));
        }

        fn send_data(&self, block: VlcFrame) {
            self.sink.push(format!("send:{}:{}", self.id, block.dts));
        }

        fn es_type(&self) -> EsType {
            self.es_type
        }
    }

    struct MockFakeEsOut {
        sink: Arc<MockSink>,
    }

    impl FakeEsOut for MockFakeEsOut {
        fn milestone_reached(&self) {
            self.sink.push("milestone".to_string());
        }

        fn send_meta(&self, group: i32, meta: &VlcMeta) {
            let title = meta.get("title").unwrap_or("");
            self.sink.push(format!("meta:{group}:{title}"));
        }
    }

    fn make_frame(dts: VlcTick) -> VlcFrame {
        let mut frame = VlcFrame::new(vec![1, 2, 3]);
        frame.dts = dts;
        frame.pts = dts;
        frame
    }

    #[test]
    fn test_schedule_commit_reorders_by_continuous_time_and_executes() {
        let sink = Arc::new(MockSink::default());
        let es1 = Arc::new(MockEsId {
            id: 1,
            es_type: EsType::Video,
            sink: Arc::clone(&sink),
        });
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();

        queue.schedule(
            Box::new(factory.create_es_out_add_command(Arc::clone(&es1) as Arc<dyn FakeEsOutId>)),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::from_demux_media(200, 200),
                make_frame(200),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::from_demux_media(100, 100),
                make_frame(100),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_control_pcr_command(
                0,
                SegmentTimes::from_demux_media(250, 250),
                250,
            )),
            EsType::Other,
        );

        assert!(!queue.is_empty());
        assert_eq!(queue.get_buffering_level().continuous, 250);
        assert_eq!(queue.get_first_times().continuous, 100);

        let last = queue.process(Times::new(SegmentTimes::default(), 250));
        assert_eq!(last.continuous, 200);
        assert_eq!(queue.get_pcr().continuous, 200);
        assert!(queue.is_empty());
        assert_eq!(
            sink.take_events(),
            vec!["create:1", "send:1:100", "send:1:200"]
        );
    }

    #[test]
    fn test_process_barrier_blocks_non_dated_packets_for_disabled_es() {
        let sink = Arc::new(MockSink::default());
        let es1 = Arc::new(MockEsId {
            id: 1,
            es_type: EsType::Video,
            sink: Arc::clone(&sink),
        });
        let es2 = Arc::new(MockEsId {
            id: 2,
            es_type: EsType::Audio,
            sink: Arc::clone(&sink),
        });
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();

        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(100),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(300),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(VLC_TICK_INVALID),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es2) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(VLC_TICK_INVALID),
            )),
            EsType::Audio,
        );
        queue.schedule(
            Box::new(factory.create_es_out_control_pcr_command(
                0,
                SegmentTimes::default(),
                300,
            )),
            EsType::Other,
        );

        let first_pass = queue.process(Times::new(SegmentTimes::default(), 200));
        assert_eq!(first_pass.continuous, 100);
        assert_eq!(
            sink.take_events(),
            vec!["send:1:100", "send:2:0"]
        );
        assert!(!queue.is_empty());

        let second_pass = queue.process(Times::new(SegmentTimes::default(), 300));
        assert_eq!(second_pass.continuous, 300);
        assert_eq!(
            sink.take_events(),
            vec!["send:1:300", "send:1:0"]
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn test_process_stops_on_del_and_discontinuity_after_data_sent() {
        let sink = Arc::new(MockSink::default());
        let es1 = Arc::new(MockEsId {
            id: 1,
            es_type: EsType::Video,
            sink: Arc::clone(&sink),
        });
        let es2 = Arc::new(MockEsId {
            id: 2,
            es_type: EsType::Audio,
            sink: Arc::clone(&sink),
        });
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();

        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es1) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(100),
            )),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_del_command(Arc::clone(&es1) as Arc<dyn FakeEsOutId>)),
            EsType::Video,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es2) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(120),
            )),
            EsType::Audio,
        );
        queue.schedule(
            Box::new(factory.create_es_out_control_reset_pcr_command()),
            EsType::Other,
        );
        queue.schedule(
            Box::new(factory.create_es_out_send_command(
                Arc::clone(&es2) as Arc<dyn FakeEsOutId>,
                SegmentTimes::default(),
                make_frame(140),
            )),
            EsType::Audio,
        );
        queue.commit();

        queue.process(Times::new(SegmentTimes::default(), 200));
        assert_eq!(sink.take_events(), vec!["send:1:100"]);

        queue.process(Times::new(SegmentTimes::default(), 200));
        assert_eq!(sink.take_events(), vec!["release:1", "send:2:120"]);

        queue.process(Times::new(SegmentTimes::default(), 200));
        assert_eq!(sink.take_events(), vec!["send:2:140"]);
        assert!(queue.is_empty());
    }

    #[test]
    fn test_buffering_amounts_meta_milestone_drop_and_abort_reset() {
        let sink = Arc::new(MockSink::default());
        let out: Arc<dyn FakeEsOut> = Arc::new(MockFakeEsOut {
            sink: Arc::clone(&sink),
        });
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();

        let mut meta = VlcMeta::new();
        meta.set("title", "stream");
        queue.schedule(
            Box::new(factory.create_es_out_meta_command(Arc::clone(&out), 1, &meta)),
            EsType::Other,
        );
        queue.schedule(
            Box::new(factory.create_es_out_milestone_command(Arc::clone(&out))),
            EsType::Other,
        );
        queue.schedule(
            Box::new(factory.create_es_out_media_progress_command(
                SegmentTimes::from_demux_media(500, 1_000),
            )),
            EsType::Other,
        );
        queue.schedule(
            Box::new(factory.create_es_out_control_pcr_command(
                1,
                SegmentTimes::from_demux_media(500, 1_000),
                600,
            )),
            EsType::Other,
        );

        let amount = queue.get_demuxed_amount(Times::new(SegmentTimes::default(), 200));
        assert_eq!(amount.continuous, 400);

        let media_amount = queue.get_demuxed_media_amount(&Times::new(
            SegmentTimes::from_demux_media(100, 200),
            100,
        ));
        assert_eq!(media_amount.continuous, 700);

        queue.set_eof(true);
        assert!(queue.is_eof());
        assert!(queue.is_draining());

        queue.process(Times::new(SegmentTimes::default(), 600));
        assert!(!queue.is_draining());
        assert_eq!(sink.take_events(), vec!["meta:1:stream", "milestone"]);

        queue.set_drop(true);
        queue.schedule(
            Box::new(factory.create_es_out_destroy_command()),
            EsType::Other,
        );
        assert!(queue.is_empty());

        queue.abort(true);
        assert!(!queue.is_eof());
        assert!(!queue.is_draining());
        assert_eq!(queue.get_pcr().continuous, VLC_TICK_INVALID);
        assert_eq!(queue.get_buffering_level().continuous, VLC_TICK_INVALID);
    }
}
