//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/plumbing/CommandsQueue.cpp`.
//!
//! Preserves upstream LGPL-2.1-or-later provenance:
//! Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! (along with the `adaptive::CommandsQueue` plumbing definitions from 2015 VideoLAN).
//!
//! Self-contained safe Rust implementation covering the adaptive demux command
//! factory, ordered `CommandsQueue`, mock `TestEsOut` / `TestEsOutId` harness,
//! and the full `commands_queue_test()` verification suite.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Adaptive elementary stream category (`adaptive::EsType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsType {
    Video,
    Audio,
    #[default]
    Other,
}

/// Command type discriminator mirroring VLC `es_out_query_e` and private adaptive commands.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CommandType {
    SetGroupPcr,
    SetGroupMeta,
    Add,
    Del,
    Destroy,
    Send,
    Discontinuity,
    Milestone,
    Progress,
}

/// Segment-relative and media-relative timestamps (`adaptive::SegmentTimes`).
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

/// Helper matching `#define DT(t) Times(SegmentTimes(), (t))` from `CommandsQueue.cpp`.
#[inline]
pub const fn dt(t: VlcTick) -> Times {
    Times::new(SegmentTimes::new(VLC_TICK_INVALID, VLC_TICK_INVALID, VLC_TICK_INVALID), t)
}

/// Abstract fake ES output (`adaptive::AbstractFakeEsOut`).
pub trait AbstractFakeEsOut: Send + Sync {
    fn milestone_reached(&self);
    fn recycle(&self, es_id: usize);
    fn create_or_recycle_real_es_id(&self, es_id: usize);
    fn set_priority(&self, priority: i32);
    fn send_data(&self, es_id: usize, block: VlcFrame);
    fn send_meta(&self, group: i32, meta: &VlcMeta);
}

/// Abstract fake ES output stream identifier (`adaptive::AbstractFakeESOutID`).
pub trait AbstractFakeEsOutId: Send + Sync {
    fn es_identifier(&self) -> usize;
    fn create(&self);
    fn release(&self);
    fn send_data(&self, block: VlcFrame);
    fn es_type(&self) -> EsType;
}

/// Output item recorded by `TestEsOut`: `(es_identifier, frame)`.
pub type OutputVal = (usize, VlcFrame);

/// Test implementation of `AbstractFakeEsOut` capturing sent frames in `output`.
#[derive(Debug, Default)]
pub struct TestEsOut {
    pub output: VecDeque<OutputVal>,
}

impl TestEsOut {
    pub fn new() -> Self {
        Self {
            output: VecDeque::new(),
        }
    }

    pub fn cleanup(&mut self) {
        self.output.clear();
    }
}

/// Thread-safe handle wrapper around `TestEsOut` implementing `AbstractFakeEsOut`.
#[derive(Debug, Clone, Default)]
pub struct SharedTestEsOut {
    inner: Arc<Mutex<TestEsOut>>,
}

impl SharedTestEsOut {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(TestEsOut::new())),
        }
    }

    pub fn cleanup(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.cleanup();
        }
    }

    pub fn output_len(&self) -> usize {
        self.inner.lock().map(|g| g.output.len()).unwrap_or(0)
    }

    pub fn is_output_empty(&self) -> bool {
        self.inner.lock().map(|g| g.output.is_empty()).unwrap_or(true)
    }

    pub fn pop_front(&self) -> Option<OutputVal> {
        self.inner
            .lock()
            .ok()
            .and_then(|mut g| g.output.pop_front())
    }
}

impl AbstractFakeEsOut for SharedTestEsOut {
    fn milestone_reached(&self) {}
    fn recycle(&self, _es_id: usize) {}
    fn create_or_recycle_real_es_id(&self, _es_id: usize) {}
    fn set_priority(&self, _priority: i32) {}

    fn send_data(&self, es_id: usize, block: VlcFrame) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.output.push_back((es_id, block));
        }
    }

    fn send_meta(&self, _group: i32, _meta: &VlcMeta) {}
}

static NEXT_TEST_ES_ID: AtomicUsize = AtomicUsize::new(1);

/// Test implementation of `AbstractFakeESOutID` forwarding frames to `SharedTestEsOut`.
#[derive(Debug, Clone)]
pub struct TestEsOutId {
    id: usize,
    out: SharedTestEsOut,
}

impl TestEsOutId {
    pub fn new(out: SharedTestEsOut) -> Self {
        Self {
            id: NEXT_TEST_ES_ID.fetch_add(1, Ordering::Relaxed),
            out,
        }
    }

    pub fn id(&self) -> usize {
        self.id
    }
}

impl AbstractFakeEsOutId for TestEsOutId {
    fn es_identifier(&self) -> usize {
        self.id
    }

    fn create(&self) {}
    fn release(&self) {}

    fn send_data(&self, block: VlcFrame) {
        self.out.send_data(self.id, block);
    }

    fn es_type(&self) -> EsType {
        EsType::Other
    }
}

/// Abstract queued ES command (`adaptive::AbstractCommand`).
pub trait AbstractCommand: Send {
    fn execute(&mut self);
    fn get_times(&self) -> &Times;
    fn get_type(&self) -> CommandType;
    fn es_identifier(&self) -> Option<usize> {
        None
    }
}

/// Command sending a packet to an `AbstractFakeEsOutId` (`adaptive::EsOutSendCommand`).
pub struct EsOutSendCommand {
    fake_id: Arc<dyn AbstractFakeEsOutId>,
    times: Times,
    block: Option<VlcFrame>,
}

impl EsOutSendCommand {
    pub fn new(
        fake_id: Arc<dyn AbstractFakeEsOutId>,
        segment_times: SegmentTimes,
        block: VlcFrame,
    ) -> Self {
        let dts = block.dts;
        Self {
            fake_id,
            times: Times::new(segment_times, dts),
            block: Some(block),
        }
    }
}

impl AbstractCommand for EsOutSendCommand {
    fn execute(&mut self) {
        if let Some(block) = self.block.take() {
            self.fake_id.send_data(block);
        }
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Send
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command deleting/releasing an `AbstractFakeEsOutId` (`adaptive::EsOutDelCommand`).
pub struct EsOutDelCommand {
    fake_id: Arc<dyn AbstractFakeEsOutId>,
    times: Times,
}

impl EsOutDelCommand {
    pub fn new(fake_id: Arc<dyn AbstractFakeEsOutId>) -> Self {
        Self {
            fake_id,
            times: Times::default(),
        }
    }
}

impl AbstractCommand for EsOutDelCommand {
    fn execute(&mut self) {
        self.fake_id.release();
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Del
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command creating a real ES on the adaptive demux (`adaptive::EsOutAddCommand`).
pub struct EsOutAddCommand {
    fake_id: Arc<dyn AbstractFakeEsOutId>,
    times: Times,
}

impl EsOutAddCommand {
    pub fn new(fake_id: Arc<dyn AbstractFakeEsOutId>) -> Self {
        Self {
            fake_id,
            times: Times::default(),
        }
    }
}

impl AbstractCommand for EsOutAddCommand {
    fn execute(&mut self) {
        self.fake_id.create();
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Add
    }

    fn es_identifier(&self) -> Option<usize> {
        Some(self.fake_id.es_identifier())
    }
}

/// Command setting PCR for a stream group (`adaptive::EsOutControlPCRCommand`).
pub struct EsOutControlPcrCommand {
    #[allow(dead_code)]
    group: i32,
    times: Times,
}

impl EsOutControlPcrCommand {
    pub fn new(group: i32, segment_times: SegmentTimes, pcr: VlcTick) -> Self {
        Self {
            group,
            times: Times::new(segment_times, pcr),
        }
    }
}

impl AbstractCommand for EsOutControlPcrCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::SetGroupPcr
    }
}

/// Command destroying the ES output (`adaptive::EsOutDestroyCommand`).
pub struct EsOutDestroyCommand {
    times: Times,
}

impl EsOutDestroyCommand {
    pub fn new() -> Self {
        Self {
            times: Times::default(),
        }
    }
}

impl Default for EsOutDestroyCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractCommand for EsOutDestroyCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Destroy
    }
}

/// Command resetting PCR on discontinuity (`adaptive::EsOutControlResetPCRCommand`).
pub struct EsOutControlResetPcrCommand {
    times: Times,
}

impl EsOutControlResetPcrCommand {
    pub fn new() -> Self {
        Self {
            times: Times::default(),
        }
    }
}

impl Default for EsOutControlResetPcrCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractCommand for EsOutControlResetPcrCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Discontinuity
    }
}

/// Command forwarding group metadata (`adaptive::EsOutMetaCommand`).
pub struct EsOutMetaCommand {
    out: Arc<dyn AbstractFakeEsOut>,
    group: i32,
    meta: VlcMeta,
    times: Times,
}

impl EsOutMetaCommand {
    pub fn new(out: Arc<dyn AbstractFakeEsOut>, group: i32, meta: VlcMeta) -> Self {
        Self {
            out,
            group,
            meta,
            times: Times::default(),
        }
    }
}

impl AbstractCommand for EsOutMetaCommand {
    fn execute(&mut self) {
        self.out.send_meta(self.group, &self.meta);
    }

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::SetGroupMeta
    }
}

/// Command signaling a milestone (`adaptive::EsOutMilestoneCommand`).
pub struct EsOutMilestoneCommand {
    out: Arc<dyn AbstractFakeEsOut>,
    times: Times,
}

impl EsOutMilestoneCommand {
    pub fn new(out: Arc<dyn AbstractFakeEsOut>) -> Self {
        Self {
            out,
            times: Times::default(),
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

    fn get_type(&self) -> CommandType {
        CommandType::Milestone
    }
}

/// Command reporting media buffering progress (`adaptive::EsOutMediaProgressCommand`).
pub struct EsOutMediaProgressCommand {
    times: Times,
}

impl EsOutMediaProgressCommand {
    pub fn new(segment_times: SegmentTimes) -> Self {
        Self {
            times: Times::new(segment_times, VLC_TICK_INVALID),
        }
    }
}

impl AbstractCommand for EsOutMediaProgressCommand {
    fn execute(&mut self) {}

    fn get_times(&self) -> &Times {
        &self.times
    }

    fn get_type(&self) -> CommandType {
        CommandType::Progress
    }
}

/// Factory creating queued ES commands (`adaptive::CommandsFactory`).
#[derive(Debug, Default, Clone, Copy)]
pub struct CommandsFactory;

impl CommandsFactory {
    pub fn new() -> Self {
        Self
    }

    pub fn create_es_out_send_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
        t: SegmentTimes,
        block: VlcFrame,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutSendCommand::new(id, t, block))
    }

    pub fn create_es_out_del_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutDelCommand::new(id))
    }

    pub fn create_es_out_add_command(
        &self,
        id: Arc<dyn AbstractFakeEsOutId>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutAddCommand::new(id))
    }

    pub fn create_es_out_control_pcr_command(
        &self,
        group: i32,
        t: SegmentTimes,
        pcr: VlcTick,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutControlPcrCommand::new(group, t, pcr))
    }

    pub fn create_es_out_destroy_command(&self) -> Box<dyn AbstractCommand> {
        Box::new(EsOutDestroyCommand::new())
    }

    pub fn create_es_out_control_reset_pcr_command(&self) -> Box<dyn AbstractCommand> {
        Box::new(EsOutControlResetPcrCommand::new())
    }

    pub fn create_es_out_meta_command(
        &self,
        out: Arc<dyn AbstractFakeEsOut>,
        group: i32,
        meta: &VlcMeta,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMetaCommand::new(out, group, meta.clone()))
    }

    pub fn create_es_out_milestone_command(
        &self,
        out: Arc<dyn AbstractFakeEsOut>,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMilestoneCommand::new(out))
    }

    pub fn create_es_out_media_progress_command(
        &self,
        t: SegmentTimes,
    ) -> Box<dyn AbstractCommand> {
        Box::new(EsOutMediaProgressCommand::new(t))
    }
}

struct QueueEntry {
    seq: u64,
    command: Box<dyn AbstractCommand>,
}

fn compare_commands(a: &QueueEntry, b: &QueueEntry) -> bool {
    let ta = a.command.get_times().continuous;
    let tb = b.command.get_times().continuous;
    if ta == tb {
        // Reorder the initial clock PCR setting PCR0 DTS0 PCR0 DTS1 PCR1
        // so it appears after the block, avoiding it not being output.
        if a.command.get_type() == CommandType::SetGroupPcr
            && b.command.get_type() == CommandType::Send
            && a.seq < b.seq
        {
            return false;
        }
        a.seq < b.seq
    } else if ta == VLC_TICK_INVALID || tb == VLC_TICK_INVALID {
        a.seq < b.seq
    } else {
        ta < tb
    }
}

/// Stable merge sort matching `std::list::sort(compareCommands)` semantics,
/// including non-transitive `VLC_TICK_INVALID` ordering preservation.
fn merge_sort_entries(entries: &mut Vec<QueueEntry>) {
    let len = entries.len();
    if len <= 1 {
        return;
    }
    let mut right = entries.split_off(len / 2);
    merge_sort_entries(entries);
    merge_sort_entries(&mut right);

    let left = std::mem::take(entries);
    entries.reserve(left.len() + right.len());

    let mut left_iter = left.into_iter().peekable();
    let mut right_iter = right.into_iter().peekable();

    loop {
        match (left_iter.peek(), right_iter.peek()) {
            (Some(l), Some(r)) => {
                if compare_commands(r, l) {
                    if let Some(item) = right_iter.next() {
                        entries.push(item);
                    }
                } else if let Some(item) = left_iter.next() {
                    entries.push(item);
                }
            }
            (Some(_), None) => {
                entries.extend(left_iter);
                break;
            }
            (None, Some(_)) => {
                entries.extend(right_iter);
                break;
            }
            (None, None) => break,
        }
    }
}

/// Abstract commands queue interface (`adaptive::AbstractCommandsQueue`).
pub trait AbstractCommandsQueue {
    fn schedule(&mut self, command: Box<dyn AbstractCommand>, es_type: EsType);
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

/// Time-ordered command queue (`adaptive::CommandsQueue`).
pub struct CommandsQueue {
    b_draining: bool,
    b_drop: bool,
    b_eof: bool,
    incoming: Vec<QueueEntry>,
    commands: VecDeque<QueueEntry>,
    bufferinglevel_media: SegmentTimes,
    bufferinglevel: Times,
    pcr: Times,
    next_sequence: u64,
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
            bufferinglevel_media: SegmentTimes::default(),
            bufferinglevel: Times::default(),
            pcr: Times::default(),
            next_sequence: 0,
        }
    }

    fn locked_commit(&mut self) {
        merge_sort_entries(&mut self.incoming);
        self.commands.extend(self.incoming.drain(..));
    }

    fn locked_set_draining(&mut self) {
        self.locked_commit();
        self.b_draining = !self.commands.is_empty();
    }
}

impl AbstractCommandsQueue for CommandsQueue {
    fn schedule(&mut self, command: Box<dyn AbstractCommand>, _es_type: EsType) {
        if self.b_drop {
            drop(command);
        } else if command.get_type() == CommandType::Progress {
            self.bufferinglevel_media = command.get_times().segment;
            drop(command);
        } else if command.get_type() == CommandType::SetGroupPcr {
            if command.get_times().continuous != VLC_TICK_INVALID {
                self.bufferinglevel = *command.get_times();
                self.locked_commit();
            } else {
                // Try to use the reordered/committed tail when the PCR was invalid.
                self.locked_commit();
                if let Some(back) = self.commands.back() {
                    if back.command.get_times().continuous != VLC_TICK_INVALID {
                        self.bufferinglevel = *back.command.get_times();
                    }
                }
            }
            let seq = self.next_sequence;
            self.next_sequence += 1;
            self.commands.push_back(QueueEntry { seq, command });
        } else {
            let seq = self.next_sequence;
            self.next_sequence += 1;
            self.incoming.push(QueueEntry { seq, command });
        }
    }

    fn process(&mut self, barrier: Times) -> Times {
        let mut last_dts = barrier;
        let mut disabled_esids: HashSet<usize> = HashSet::new();
        let mut b_datasent = false;

        let mut output: VecDeque<QueueEntry> = VecDeque::new();
        let mut input = std::mem::take(&mut self.commands);

        while let Some(front) = input.front() {
            let cmd_type = front.command.get_type();

            if cmd_type == CommandType::Del && b_datasent {
                break;
            }
            if cmd_type == CommandType::Discontinuity && b_datasent {
                break;
            }
            if cmd_type == CommandType::SetGroupPcr
                && front.command.get_times().continuous > barrier.continuous
            {
                break;
            }

            let entry = match input.pop_front() {
                Some(e) => e,
                None => break,
            };
            b_datasent = true;

            if cmd_type == CommandType::Send {
                let id = entry.command.es_identifier();
                let cont = entry.command.get_times().continuous;

                if cont > barrier.continuous {
                    if let Some(es_id) = id {
                        disabled_esids.insert(es_id);
                    }
                    self.commands.push_back(entry);
                } else if cont == VLC_TICK_INVALID {
                    let is_disabled = id.is_some_and(|es_id| disabled_esids.contains(&es_id));
                    if !is_disabled {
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

        // Push remaining ones if we broke out above.
        self.commands.extend(input);

        if self.commands.is_empty() && self.b_draining {
            self.b_draining = false;
        }

        // Execute selected commands.
        while let Some(mut entry) = output.pop_front() {
            if entry.command.get_type() == CommandType::Send {
                let times = *entry.command.get_times();
                if times.continuous != VLC_TICK_INVALID {
                    last_dts = times;
                }
            }
            entry.command.execute();
        }
        self.pcr = last_dts;

        last_dts
    }

    fn abort(&mut self, b_reset: bool) {
        self.commands.extend(self.incoming.drain(..));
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
        for entry in &self.commands {
            let times = *entry.command.get_times();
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

fn expect(cond: bool, msg: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("CommandsQueue_test failed: {msg}")))
    }
}

/// Exact port of `CommandsQueue_test()` from `modules/demux/adaptive/test/plumbing/CommandsQueue.cpp`.
pub fn commands_queue_test() -> VlcResult<()> {
    let esout = SharedTestEsOut::new();
    let factory = CommandsFactory::new();
    let mut queue = CommandsQueue::new();

    let id0 = Arc::new(TestEsOutId::new(esout.clone()));

    expect(!queue.is_eof(), "initial is_eof == false")?;
    expect(!queue.is_draining(), "initial is_draining == false")?;
    expect(queue.is_empty(), "initial is_empty == true")?;
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == 0,
        "initial get_demuxed_amount == 0",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_INVALID,
        "initial get_buffering_level == VLC_TICK_INVALID",
    )?;
    expect(
        queue.get_first_times().continuous == VLC_TICK_INVALID,
        "initial get_first_times == VLC_TICK_INVALID",
    )?;
    expect(
        queue.get_pcr().continuous == VLC_TICK_INVALID,
        "initial get_pcr == VLC_TICK_INVALID",
    )?;

    let cmd = factory.create_es_out_add_command(id0.clone());
    queue.schedule(cmd, EsType::Other);
    let cmd = factory.create_es_out_del_command(id0.clone());
    queue.schedule(cmd, EsType::Other);
    for _ in 0..3 {
        queue.process(Times::new(SegmentTimes::default(), VlcTick::MAX));
    }
    expect(!queue.is_empty(), "uncommitted queue not empty")?;
    queue.commit();
    for _ in 0..3 {
        queue.process(Times::new(SegmentTimes::default(), VlcTick::MAX));
    }
    expect(!queue.is_eof(), "post-commit is_eof == false")?;
    expect(!queue.is_draining(), "post-commit is_draining == false")?;
    expect(queue.is_empty(), "post-commit is_empty == true")?;
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == 0,
        "post-commit get_demuxed_amount == 0",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_INVALID,
        "post-commit get_buffering_level == VLC_TICK_INVALID",
    )?;
    expect(
        queue.get_pcr().continuous == VlcTick::MAX,
        "post-commit get_pcr == VlcTick::MAX",
    )?;

    queue.abort(true);
    esout.cleanup();

    // Feed data in.
    for i in 0..10_i64 {
        let mut data = VlcFrame::new(Vec::new());
        data.dts = VLC_TICK_0 + vlc_tick_from_sec(i);
        let cmd = factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), data);
        queue.schedule(cmd, EsType::Other);
    }
    expect(
        queue.get_pcr().continuous == VLC_TICK_INVALID,
        "before PCR get_pcr == VLC_TICK_INVALID",
    )?;
    expect(
        queue.get_first_times().continuous == VLC_TICK_INVALID,
        "before PCR get_first_times == VLC_TICK_INVALID",
    )?;
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == 0,
        "before PCR get_demuxed_amount == 0",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_INVALID,
        "before PCR get_buffering_level == VLC_TICK_INVALID",
    )?;

    // Commit some via PCR.
    let cmd = factory.create_es_out_control_pcr_command(
        0,
        SegmentTimes::default(),
        VLC_TICK_0 + vlc_tick_from_sec(8),
    );
    queue.schedule(cmd, EsType::Other);
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == vlc_tick_from_sec(8),
        "PCR committed data up to 8s",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_0 + vlc_tick_from_sec(8),
        "buffering level == 8s",
    )?;
    expect(
        queue
            .get_demuxed_amount(dt(VLC_TICK_0 + vlc_tick_from_sec(8)))
            .continuous
            == 0,
        "demuxed amount from 8s == 0",
    )?;
    expect(
        queue
            .get_demuxed_amount(dt(VLC_TICK_0 + vlc_tick_from_sec(7)))
            .continuous
            == vlc_tick_from_sec(1),
        "demuxed amount from 7s == 1s",
    )?;
    expect(
        queue.get_pcr().continuous == VLC_TICK_INVALID,
        "PCR still invalid before process",
    )?;

    // Extend through PCR.
    let cmd = factory.create_es_out_control_pcr_command(
        0,
        SegmentTimes::default(),
        VLC_TICK_0 + vlc_tick_from_sec(10),
    );
    queue.schedule(cmd, EsType::Other);
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_0 + vlc_tick_from_sec(10),
        "extended buffering level == 10s",
    )?;
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == vlc_tick_from_sec(10),
        "extended demuxed amount == 10s",
    )?;

    // Dequeue up to 3s.
    queue.process(Times::new(
        SegmentTimes::default(),
        VLC_TICK_0 + vlc_tick_from_sec(3),
    ));
    expect(
        queue.get_pcr().continuous == VLC_TICK_0 + vlc_tick_from_sec(3),
        "PCR after 3s process",
    )?;
    expect(
        queue.get_first_times().continuous == VLC_TICK_0 + vlc_tick_from_sec(3),
        "first_times after 3s process",
    )?;
    expect(
        queue
            .get_demuxed_amount(dt(VLC_TICK_0 + vlc_tick_from_sec(3)))
            .continuous
            == vlc_tick_from_sec(7),
        "demuxed amount from 3s == 7s",
    )?;
    expect(
        queue
            .get_demuxed_amount(dt(VLC_TICK_0 + vlc_tick_from_sec(4)))
            .continuous
            == vlc_tick_from_sec(6),
        "demuxed amount from 4s == 6s",
    )?;

    // Drop mode.
    queue.set_drop(true);
    let mut data = VlcFrame::new(Vec::new());
    data.dts = VLC_TICK_0 + vlc_tick_from_sec(11);
    let cmd = factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), data);
    queue.schedule(cmd, EsType::Other);
    let cmd = factory.create_es_out_control_pcr_command(
        0,
        SegmentTimes::default(),
        VLC_TICK_0 + vlc_tick_from_sec(11),
    );
    queue.schedule(cmd, EsType::Other);
    expect(
        queue.get_pcr().continuous == VLC_TICK_0 + vlc_tick_from_sec(3),
        "PCR unchanged during drop",
    )?;
    expect(
        queue
            .get_demuxed_amount(dt(VLC_TICK_0 + vlc_tick_from_sec(3)))
            .continuous
            == vlc_tick_from_sec(7),
        "demuxed amount unchanged during drop",
    )?;
    queue.set_drop(false);

    // Empty remaining.
    expect(
        queue.get_pcr().continuous == VLC_TICK_0 + vlc_tick_from_sec(3),
        "PCR before empty",
    )?;
    queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(13)));
    expect(queue.is_empty(), "queue empty after 13s process")?;
    expect(
        queue.get_pcr().continuous == VLC_TICK_0 + vlc_tick_from_sec(9),
        "PCR == 9s (last frame dts)",
    )?;

    queue.abort(true);
    esout.cleanup();

    // Reordering across two ES IDs.
    let id1 = Arc::new(TestEsOutId::new(esout.clone()));
    let offset = vlc_tick_from_sec(100);
    for j in 0..2 {
        let id = if j % 2 != 0 { id1.clone() } else { id0.clone() };
        for i in 0..5_i64 {
            let mut data = VlcFrame::new(Vec::new());
            data.dts = VLC_TICK_0 + offset + vlc_tick_from_sec(i);
            let cmd = factory.create_es_out_send_command(id.clone(), SegmentTimes::default(), data);
            queue.schedule(cmd, EsType::Other);
        }
    }

    let cmd = factory.create_es_out_control_pcr_command(
        0,
        SegmentTimes::default(),
        VLC_TICK_0 + offset + vlc_tick_from_sec(10),
    );
    queue.schedule(cmd, EsType::Other);
    expect(esout.is_output_empty(), "output empty before process")?;
    queue.process(dt(VLC_TICK_0 + offset - 1));
    expect(esout.is_output_empty(), "output empty before offset")?;
    queue.process(dt(VLC_TICK_0 + offset + vlc_tick_from_sec(10)));
    expect(esout.output_len() == 10, "reordered output size == 10")?;
    for i in 0..5_i64 {
        let now = VLC_TICK_0 + offset + vlc_tick_from_sec(i);
        let val = esout.pop_front().ok_or_else(|| {
            VlcError::Generic("missing reordered id0 output".to_string())
        })?;
        expect(val.0 == id0.id(), "reordered pair first == id0")?;
        expect(val.1.dts == now, "reordered pair first dts == now")?;
        let val = esout.pop_front().ok_or_else(|| {
            VlcError::Generic("missing reordered id1 output".to_string())
        })?;
        expect(val.0 == id1.id(), "reordered pair second == id1")?;
        expect(val.1.dts == now, "reordered pair second dts == now")?;
    }
    expect(esout.is_output_empty(), "output empty after drain")?;
    queue.abort(true);

    // Reordering with intermediate PCR.
    for k in 0..3_i64 {
        for j in 0..2 {
            let id = if j % 2 != 0 { id1.clone() } else { id0.clone() };
            for i in 0..2_i64 {
                let mut data = VlcFrame::new(Vec::new());
                data.dts = VLC_TICK_0 + offset + vlc_tick_from_sec(k * 2 + i);
                let cmd =
                    factory.create_es_out_send_command(id.clone(), SegmentTimes::default(), data);
                queue.schedule(cmd, EsType::Other);
            }
        }
        let cmd = factory.create_es_out_control_pcr_command(
            0,
            SegmentTimes::default(),
            VLC_TICK_0 + offset + vlc_tick_from_sec((k * 2) + 1),
        );
        queue.schedule(cmd, EsType::Other);
    }
    queue.process(Times::new(SegmentTimes::default(), VlcTick::MAX));
    expect(esout.output_len() == 12, "reordering with PCR size == 12")?;
    for i in 0..12_i64 {
        let expected_id = if i % 2 != 0 { id1.id() } else { id0.id() };
        let now = VLC_TICK_0 + offset + vlc_tick_from_sec(i / 2);
        let val = esout.pop_front().ok_or_else(|| {
            VlcError::Generic("missing PCR reordered output".to_string())
        })?;
        expect(val.0 == expected_id, "PCR reordered id matches")?;
        expect(val.1.dts == now, "PCR reordered dts matches")?;
    }
    expect(esout.is_output_empty(), "output empty after PCR reordering")?;
    queue.abort(true);

    // Reordering with PCR & VLC_TICK_INVALID.
    for k in 0..3_i64 {
        for j in 0..2 {
            let id = if j % 2 != 0 { id1.clone() } else { id0.clone() };
            for i in 0..2 {
                let mut data = VlcFrame::new(Vec::new());
                if i == 0 {
                    data.dts = VLC_TICK_0 + offset + vlc_tick_from_sec(k);
                }
                let cmd =
                    factory.create_es_out_send_command(id.clone(), SegmentTimes::default(), data);
                queue.schedule(cmd, EsType::Other);
            }
        }
        let cmd = factory.create_es_out_control_pcr_command(
            0,
            SegmentTimes::default(),
            VLC_TICK_0 + offset + vlc_tick_from_sec(k),
        );
        queue.schedule(cmd, EsType::Other);
    }
    queue.process(Times::new(SegmentTimes::default(), VlcTick::MAX));
    expect(esout.output_len() == 12, "PCR & INVALID size == 12")?;
    for i in 0..6_i64 {
        let expected_id = if i % 2 != 0 { id1.id() } else { id0.id() };
        let now = VLC_TICK_0 + offset + vlc_tick_from_sec(i / 2);
        let val = esout.pop_front().ok_or_else(|| {
            VlcError::Generic("missing dated entry".to_string())
        })?;
        expect(val.0 == expected_id, "dated entry id matches")?;
        expect(val.1.dts == now, "dated entry dts == now")?;
        let val = esout.pop_front().ok_or_else(|| {
            VlcError::Generic("missing invalid-dts entry".to_string())
        })?;
        expect(val.0 == expected_id, "invalid-dts entry id matches")?;
        expect(
            val.1.dts == VLC_TICK_INVALID,
            "invalid-dts entry dts == VLC_TICK_INVALID",
        )?;
    }
    expect(esout.is_output_empty(), "output empty after PCR & INVALID")?;
    queue.abort(true);

    // Reordering PCR before PTS.
    for i in 0..2_i64 {
        let now = VLC_TICK_0 + offset + vlc_tick_from_sec(i);
        let cmd = factory.create_es_out_control_pcr_command(0, SegmentTimes::default(), now);
        queue.schedule(cmd, EsType::Other);
        let mut data = VlcFrame::new(Vec::new());
        data.dts = now;
        let cmd = factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), data);
        queue.schedule(cmd, EsType::Other);
    }
    queue.process(dt(VLC_TICK_0 + offset + vlc_tick_from_sec(0)));
    expect(esout.output_len() == 1, "PCR before PTS output size == 1")?;
    queue.abort(true);
    esout.cleanup();

    // PCR handling when set to VLC_TICK_INVALID.
    for i in 0..3_i64 {
        let mut data = VlcFrame::new(Vec::new());
        data.dts = VLC_TICK_0 + vlc_tick_from_sec(i);
        let cmd = factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), data);
        queue.schedule(cmd, EsType::Other);
    }
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == 0,
        "invalid PCR pre-schedule demuxed == 0",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_INVALID,
        "invalid PCR pre-schedule buffering_level == INVALID",
    )?;
    let cmd =
        factory.create_es_out_control_pcr_command(0, SegmentTimes::default(), VLC_TICK_INVALID);
    queue.schedule(cmd, EsType::Other);
    expect(
        queue.get_demuxed_amount(dt(VLC_TICK_0)).continuous == vlc_tick_from_sec(2),
        "invalid PCR uses committed tail (2s)",
    )?;
    expect(
        queue.get_buffering_level().continuous == VLC_TICK_0 + vlc_tick_from_sec(2),
        "invalid PCR buffering level == 2s",
    )?;
    queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(5)));
    expect(esout.output_len() == 3, "invalid PCR outputs all 3 frames")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_commands_queue_suite() {
        commands_queue_test().expect("CommandsQueue_test() should pass all assertions");
    }

    #[test]
    fn test_abort_reset_and_eof_draining() {
        let esout = SharedTestEsOut::new();
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();
        let id0 = Arc::new(TestEsOutId::new(esout));

        let mut frame = VlcFrame::new(vec![1, 2, 3]);
        frame.dts = VLC_TICK_0 + vlc_tick_from_sec(4);
        queue.schedule(
            factory.create_es_out_send_command(id0, SegmentTimes::default(), frame),
            EsType::Video,
        );

        queue.set_eof(true);
        assert!(queue.is_eof());
        assert!(queue.is_draining());
        assert!(!queue.is_empty());

        queue.set_eof(false);
        assert!(!queue.is_eof());
        assert!(!queue.is_draining());

        queue.abort(true);
        assert!(queue.is_empty());
        assert_eq!(queue.get_pcr().continuous, VLC_TICK_INVALID);
        assert_eq!(queue.get_buffering_level().continuous, VLC_TICK_INVALID);
    }

    #[test]
    fn test_discontinuity_and_media_progress() {
        let esout = SharedTestEsOut::new();
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();
        let id0 = Arc::new(TestEsOutId::new(esout.clone()));

        queue.schedule(
            factory.create_es_out_media_progress_command(SegmentTimes::new(
                VLC_TICK_0,
                VLC_TICK_0 + vlc_tick_from_sec(5),
                VLC_TICK_INVALID,
            )),
            EsType::Other,
        );
        let from = Times::new(
            SegmentTimes::new(VLC_TICK_0, VLC_TICK_0 + vlc_tick_from_sec(2), VLC_TICK_INVALID),
            VLC_TICK_0,
        );
        let media_amount = queue.get_demuxed_media_amount(&from);
        assert!(media_amount.continuous > 0);

        let mut frame1 = VlcFrame::new(vec![0xAA]);
        frame1.dts = VLC_TICK_0 + vlc_tick_from_sec(1);
        queue.schedule(
            factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), frame1),
            EsType::Audio,
        );
        queue.schedule(factory.create_es_out_control_reset_pcr_command(), EsType::Other);
        let mut frame2 = VlcFrame::new(vec![0xBB]);
        frame2.dts = VLC_TICK_0 + vlc_tick_from_sec(2);
        queue.schedule(
            factory.create_es_out_send_command(id0, SegmentTimes::default(), frame2),
            EsType::Audio,
        );
        queue.commit();

        // First process sends frame1 and stops at the Discontinuity boundary.
        queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(10)));
        assert_eq!(esout.output_len(), 1);

        // Second process drains Discontinuity and frame2.
        queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(10)));
        assert_eq!(esout.output_len(), 2);
    }

    #[test]
    fn test_non_dated_blocked_after_above_barrier_same_es() {
        let esout = SharedTestEsOut::new();
        let factory = CommandsFactory::new();
        let mut queue = CommandsQueue::new();
        let id0 = Arc::new(TestEsOutId::new(esout.clone()));
        let id1 = Arc::new(TestEsOutId::new(esout.clone()));

        // id0 gets a frame above barrier (5s), followed by a non-dated frame.
        let mut above = VlcFrame::new(vec![1]);
        above.dts = VLC_TICK_0 + vlc_tick_from_sec(5);
        queue.schedule(
            factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), above),
            EsType::Video,
        );
        let nondated_id0 = VlcFrame::new(vec![2]);
        queue.schedule(
            factory.create_es_out_send_command(id0.clone(), SegmentTimes::default(), nondated_id0),
            EsType::Video,
        );

        // id1 gets a non-dated frame (should still be delivered at barrier 2s).
        let nondated_id1 = VlcFrame::new(vec![3]);
        queue.schedule(
            factory.create_es_out_send_command(id1.clone(), SegmentTimes::default(), nondated_id1),
            EsType::Audio,
        );

        queue.commit();
        queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(2)));
        assert_eq!(esout.output_len(), 1);
        let (sent_id, sent_frame) = esout.pop_front().unwrap();
        assert_eq!(sent_id, id1.id());
        assert_eq!(sent_frame.data, vec![3]);
        assert!(!queue.is_empty());

        // Processing past 5s delivers the remaining two frames for id0 in order.
        queue.process(dt(VLC_TICK_0 + vlc_tick_from_sec(6)));
        assert_eq!(esout.output_len(), 2);
        assert!(queue.is_empty());
    }
}
