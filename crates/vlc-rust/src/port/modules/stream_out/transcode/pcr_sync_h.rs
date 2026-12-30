//! Pure-Rust port of `videolan/vlc` header `modules/stream_out/transcode/pcr_sync.h`
//! (PCR synchronization interface and state machine for asynchronous stream-output
//! frame processing units such as `transcode`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/stream_out/transcode/pcr_sync.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.
//!
//! Schematic overview from upstream:
//! ```text
//!                +------------------+
//! ES-1 Frames -->|   Async Frames   |------>
//! ES-2 Frames -->|  Processing Unit |------>
//!                +------------------+
//!         PCR ----------------------------->
//!         ^
//!         +- PCR doesn't go through the processing unit, thus needs to be synchronized to the
//!            unit's frame output to be relevant.
//! ```

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Status code returned by [`vlc_pcr_sync_SignalPCR`] when the signaled PCR can be
/// immediately forwarded without queuing (`-EAGAIN` in upstream `pcr_sync.h`).
pub const VLC_PCR_SYNC_FORWARD_PCR: i32 = -11;

/// Frame discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY` from `vlc_frame.h`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// C-compatible success status (`VLC_SUCCESS`).
pub const VLC_PCR_SYNC_SUCCESS: i32 = 0;

/// C-compatible error status when an invalid ES ID or poisoned lock is encountered.
pub const VLC_PCR_SYNC_EGENERIC: i32 = -1;

/// Idiomatic Rust outcome returned by [`VlcPcrSync::signal_pcr`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PcrSignalStatus {
    /// The PCR was queued behind pending asynchronous frames (`VLC_SUCCESS`).
    Queued,
    /// All active elementary streams are caught up and no prior PCR is pending,
    /// so the caller can forward this PCR immediately (`VLC_PCR_SYNC_FORWARD_PCR`).
    ForwardImmediately,
}

impl PcrSignalStatus {
    /// Converts this outcome to the corresponding upstream C status code.
    pub const fn to_vlc_code(self) -> i32 {
        match self {
            Self::Queued => VLC_PCR_SYNC_SUCCESS,
            Self::ForwardImmediately => VLC_PCR_SYNC_FORWARD_PCR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EsDtsEntry {
    dts: VlcTick,
    passed: bool,
    discontinuity: VlcTick,
    present: bool,
}

impl EsDtsEntry {
    const fn absent() -> Self {
        Self {
            dts: VLC_TICK_INVALID,
            passed: false,
            discontinuity: VLC_TICK_INVALID,
            present: false,
        }
    }
}

#[derive(Debug, Clone)]
struct PcrEvent {
    seq_id: u64,
    pcr: VlcTick,
    es_last_dts_entries: Vec<EsDtsEntry>,
    entries_left: usize,
    no_frame_before: bool,
}

#[derive(Debug, Clone)]
struct EsData {
    is_deleted: bool,
    last_input_dts: VlcTick,
    last_output_dts: VlcTick,
    discontinuity: VlcTick,
    last_pcr_event_id: Option<u64>,
}

impl EsData {
    const fn new() -> Self {
        Self {
            is_deleted: false,
            last_input_dts: VLC_TICK_INVALID,
            last_output_dts: VLC_TICK_INVALID,
            discontinuity: VLC_TICK_INVALID,
            last_pcr_event_id: None,
        }
    }
}

#[derive(Debug, Default)]
struct PcrSyncState {
    pcr_events: VecDeque<PcrEvent>,
    es_data: Vec<EsData>,
    next_seq_id: u64,
}

impl PcrSyncState {
    fn should_fast_forward_pcr(&self) -> bool {
        if !self.pcr_events.is_empty() {
            return false;
        }
        self.es_data
            .iter()
            .filter(|es| !es.is_deleted)
            .all(|es| es.last_output_dts == es.last_input_dts)
    }

    fn had_frame_input_since_last_pcr(&self) -> bool {
        let Some(last_event) = self.pcr_events.back() else {
            return true;
        };

        for (idx, curr) in self.es_data.iter().enumerate() {
            if curr.is_deleted || curr.last_input_dts == VLC_TICK_INVALID {
                continue;
            }
            match last_event.es_last_dts_entries.get(idx) {
                Some(entry) if entry.present => {
                    if curr.last_input_dts != entry.dts {
                        return true;
                    }
                }
                _ => return true,
            }
        }
        false
    }

    fn signal_pcr(&mut self, pcr: VlcTick) -> PcrSignalStatus {
        if self.should_fast_forward_pcr() {
            return PcrSignalStatus::ForwardImmediately;
        }

        let no_frame_before = !self.had_frame_input_since_last_pcr();
        let mut entries_left = 0usize;
        let mut entries = Vec::with_capacity(self.es_data.len());

        for es in &mut self.es_data {
            if es.is_deleted {
                entries.push(EsDtsEntry::absent());
            } else {
                entries.push(EsDtsEntry {
                    dts: es.last_input_dts,
                    passed: false,
                    discontinuity: es.discontinuity,
                    present: true,
                });
                if es.last_input_dts != VLC_TICK_INVALID {
                    entries_left += 1;
                }
                es.discontinuity = VLC_TICK_INVALID;
            }
        }

        let seq_id = self.next_seq_id;
        self.next_seq_id = self.next_seq_id.saturating_add(1);

        self.pcr_events.push_back(PcrEvent {
            seq_id,
            pcr,
            es_last_dts_entries: entries,
            entries_left,
            no_frame_before,
        });

        PcrSignalStatus::Queued
    }

    fn new_es_id(&mut self) -> u32 {
        for (idx, es) in self.es_data.iter_mut().enumerate() {
            if es.is_deleted {
                *es = EsData::new();
                return idx as u32;
            }
        }
        let id = self.es_data.len() as u32;
        self.es_data.push(EsData::new());
        id
    }

    fn del_es_id(&mut self, id: u32) -> bool {
        let Some(es) = self.es_data.get_mut(id as usize) else {
            return false;
        };
        es.is_deleted = true;
        true
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        let Some(es) = self.es_data.get_mut(id as usize) else {
            return;
        };
        if es.is_deleted {
            return;
        }
        if frame.dts != VLC_TICK_INVALID {
            es.last_input_dts = frame.dts;
        }
        if (frame.flags & VLC_FRAME_FLAG_DISCONTINUITY) != 0 && frame.dts != VLC_TICK_INVALID {
            es.discontinuity = frame.dts;
        }
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        let idx = id as usize;
        let Some(es) = self.es_data.get_mut(idx) else {
            return VLC_TICK_INVALID;
        };
        if es.is_deleted {
            return VLC_TICK_INVALID;
        }
        es.last_output_dts = frame.dts;
        let target_seq_id = es.last_pcr_event_id;

        let event_pos = match target_seq_id {
            None => {
                if self.pcr_events.is_empty() {
                    None
                } else {
                    Some(0)
                }
            }
            Some(seq) => self.pcr_events.iter().position(|ev| ev.seq_id >= seq),
        };

        let Some(pos) = event_pos else {
            return VLC_TICK_INVALID;
        };

        let next_seq_id = self.pcr_events.get(pos + 1).map(|ev| ev.seq_id);
        let pcr = self.pcr_events[pos].pcr;
        let no_frame_before = self.pcr_events[pos].no_frame_before;

        if no_frame_before {
            self.es_data[idx].last_pcr_event_id = next_seq_id;
            self.pcr_events.remove(pos);
            return pcr;
        }

        let should_remove = {
            let ev = &mut self.pcr_events[pos];
            let Some(dts_entry) = ev.es_last_dts_entries.get_mut(idx) else {
                return VLC_TICK_INVALID;
            };
            if !dts_entry.present {
                return VLC_TICK_INVALID;
            }
            if dts_entry.dts == VLC_TICK_INVALID {
                self.es_data[idx].last_pcr_event_id = next_seq_id;
                return VLC_TICK_INVALID;
            }
            if dts_entry.discontinuity != VLC_TICK_INVALID && frame.dts > dts_entry.discontinuity {
                return VLC_TICK_INVALID;
            }
            if frame.dts < dts_entry.dts {
                return VLC_TICK_INVALID;
            }
            if dts_entry.passed {
                return VLC_TICK_INVALID;
            }

            dts_entry.passed = true;
            ev.entries_left = ev.entries_left.saturating_sub(1);
            ev.entries_left == 0
        };

        self.es_data[idx].last_pcr_event_id = next_seq_id;
        if should_remove {
            self.pcr_events.remove(pos);
            pcr
        } else {
            VLC_TICK_INVALID
        }
    }
}

/// Safe pure-Rust PCR-Sync state machine (`vlc_pcr_sync_t`).
///
/// Synchronizes PCR events against one or more asynchronous elementary-stream
/// processing pipelines so downstream muxers receive PCR updates only after all
/// preceding input frames have exited the processing unit.
#[derive(Debug, Default)]
pub struct VlcPcrSync {
    state: Mutex<PcrSyncState>,
}

/// C-compatible type alias matching `typedef struct vlc_pcr_sync vlc_pcr_sync_t`.
#[allow(non_camel_case_types)]
pub type vlc_pcr_sync_t = VlcPcrSync;

impl VlcPcrSync {
    /// Allocates and initializes a new [`VlcPcrSync`] instance (`vlc_pcr_sync_New`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new ES ID to provide an ES context to frame input/output
    /// (`vlc_pcr_sync_NewESID`).
    pub fn new_es_id(&self) -> VlcResult<u32> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("pcr_sync mutex poisoned".to_string()))?;
        Ok(state.new_es_id())
    }

    /// Marks the given ES ID as deleted (`vlc_pcr_sync_DelESID`).
    pub fn del_es_id(&self, id: u32) -> VlcResult<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("pcr_sync mutex poisoned".to_string()))?;
        if state.del_es_id(id) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!("unknown ES ID {id}")))
        }
    }

    /// Signals a frame entering the asynchronous frame processing unit
    /// (`vlc_pcr_sync_SignalFrame`).
    ///
    /// Its DTS is cached and used in subsequent [`Self::signal_pcr`] calls to
    /// determine the correct PCR forwarding point.
    pub fn signal_frame(&self, id: u32, frame: &VlcFrame) {
        if let Ok(mut state) = self.state.lock() {
            state.signal_frame(id, frame);
        }
    }

    /// Signals a frame exiting the asynchronous frame processing unit
    /// (`vlc_pcr_sync_SignalFrameOutput`).
    ///
    /// Returns the following PCR to forward, or [`VLC_TICK_INVALID`] if no PCR
    /// is ready after this frame. May be called repeatedly with the same frame
    /// to drain multiple consecutive PCR events.
    pub fn signal_frame_output(&self, id: u32, frame: &VlcFrame) -> VlcTick {
        let Ok(mut state) = self.state.lock() else {
            return VLC_TICK_INVALID;
        };
        state.signal_frame_output(id, frame)
    }

    /// Signals a PCR event (`vlc_pcr_sync_SignalPCR`).
    ///
    /// Returns [`PcrSignalStatus::ForwardImmediately`] if all ES pipelines are
    /// synchronized and no queued PCRs remain, or [`PcrSignalStatus::Queued`]
    /// if the PCR was queued pending frame output.
    pub fn signal_pcr(&self, pcr: VlcTick) -> VlcResult<PcrSignalStatus> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("pcr_sync mutex poisoned".to_string()))?;
        Ok(state.signal_pcr(pcr))
    }

    /// Returns the number of queued PCR events waiting for frame outputs.
    pub fn pending_pcr_count(&self) -> usize {
        self.state.lock().map(|s| s.pcr_events.len()).unwrap_or(0)
    }

    /// Returns the number of currently active (non-deleted) ES IDs.
    pub fn active_es_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| s.es_data.iter().filter(|e| !e.is_deleted).count())
            .unwrap_or(0)
    }
}

/// Allocates and initializes a new `vlc_pcr_sync_t` (`vlc_pcr_sync_New`).
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_New() -> Option<Box<vlc_pcr_sync_t>> {
    Some(Box::new(VlcPcrSync::new()))
}

/// Deletes a `vlc_pcr_sync_t` and discards its internal state (`vlc_pcr_sync_Delete`).
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_Delete(pcr_sync: Box<vlc_pcr_sync_t>) {
    drop(pcr_sync);
}

/// Creates a new ES ID on `pcr_sync` (`vlc_pcr_sync_NewESID`).
///
/// Writes the assigned ID to `id` and returns [`VLC_PCR_SYNC_SUCCESS`] on success.
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_NewESID(pcr_sync: &vlc_pcr_sync_t, id: &mut u32) -> i32 {
    match pcr_sync.new_es_id() {
        Ok(assigned) => {
            *id = assigned;
            VLC_PCR_SYNC_SUCCESS
        }
        Err(_) => VLC_PCR_SYNC_EGENERIC,
    }
}

/// Deletes the given ES ID from `pcr_sync` (`vlc_pcr_sync_DelESID`).
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_DelESID(pcr_sync: &vlc_pcr_sync_t, id: u32) {
    let _ = pcr_sync.del_es_id(id);
}

/// Signals a frame input from the Frame Processing Unit (`vlc_pcr_sync_SignalFrame`).
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_SignalFrame(pcr_sync: &vlc_pcr_sync_t, id: u32, frame: &VlcFrame) {
    pcr_sync.signal_frame(id, frame);
}

/// Signals a frame output from the Frame Processing Unit (`vlc_pcr_sync_SignalFrameOutput`).
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_SignalFrameOutput(
    pcr_sync: &vlc_pcr_sync_t,
    id: u32,
    frame: &VlcFrame,
) -> VlcTick {
    pcr_sync.signal_frame_output(id, frame)
}

/// Signals a PCR event (`vlc_pcr_sync_SignalPCR`).
///
/// Returns [`VLC_PCR_SYNC_FORWARD_PCR`] when the signaled PCR can be immediately
/// forwarded without queuing, or [`VLC_PCR_SYNC_SUCCESS`] when queued.
#[allow(non_snake_case)]
pub fn vlc_pcr_sync_SignalPCR(pcr_sync: &vlc_pcr_sync_t, pcr: VlcTick) -> i32 {
    match pcr_sync.signal_pcr(pcr) {
        Ok(status) => status.to_vlc_code(),
        Err(_) => VLC_PCR_SYNC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_with_dts(dts: VlcTick, flags: u32) -> VlcFrame {
        let mut f = VlcFrame::new(Vec::new());
        f.dts = dts;
        f.pts = dts;
        f.flags = flags;
        f
    }

    #[test]
    fn fast_forward_when_idle_or_caught_up() {
        let sync = vlc_pcr_sync_New().expect("allocation succeeds");
        let mut es0 = 0;
        assert_eq!(vlc_pcr_sync_NewESID(&sync, &mut es0), VLC_PCR_SYNC_SUCCESS);
        assert_eq!(es0, 0);

        // No pending input frames -> PCR fast-forwards immediately.
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, vlc_tick_from_ms(100)),
            VLC_PCR_SYNC_FORWARD_PCR
        );

        let f1 = frame_with_dts(vlc_tick_from_ms(50), 0);
        vlc_pcr_sync_SignalFrame(&sync, es0, &f1);
        // Output hasn't caught up yet -> PCR must queue.
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, vlc_tick_from_ms(120)),
            VLC_PCR_SYNC_SUCCESS
        );
        assert_eq!(sync.pending_pcr_count(), 1);

        // Frame output releases queued PCR.
        assert_eq!(
            vlc_pcr_sync_SignalFrameOutput(&sync, es0, &f1),
            vlc_tick_from_ms(120)
        );
        assert_eq!(sync.pending_pcr_count(), 0);

        // Now caught up -> next PCR fast-forwards again.
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, vlc_tick_from_ms(200)),
            VLC_PCR_SYNC_FORWARD_PCR
        );
        vlc_pcr_sync_Delete(sync);
    }

    #[test]
    fn multi_es_waits_for_all_streams_and_drains_consecutive_pcrs() {
        let sync = VlcPcrSync::new();
        let es_video = sync.new_es_id().unwrap();
        let es_audio = sync.new_es_id().unwrap();

        let v1 = frame_with_dts(vlc_tick_from_ms(10), 0);
        let a1 = frame_with_dts(vlc_tick_from_ms(20), 0);
        sync.signal_frame(es_video, &v1);
        sync.signal_frame(es_audio, &a1);

        // First PCR waits for both ESes; second PCR has no_frame_before = true.
        assert_eq!(
            sync.signal_pcr(vlc_tick_from_ms(30)).unwrap(),
            PcrSignalStatus::Queued
        );
        assert_eq!(
            sync.signal_pcr(vlc_tick_from_ms(40)).unwrap(),
            PcrSignalStatus::Queued
        );
        assert_eq!(sync.pending_pcr_count(), 2);

        // Video outputs v1 -> audio still pending, so no PCR yet.
        assert_eq!(sync.signal_frame_output(es_video, &v1), VLC_TICK_INVALID);
        // Audio outputs a1 -> releases first PCR, then second call drains no_frame_before PCR.
        assert_eq!(sync.signal_frame_output(es_audio, &a1), vlc_tick_from_ms(30));
        assert_eq!(sync.signal_frame_output(es_audio, &a1), vlc_tick_from_ms(40));
        assert_eq!(sync.signal_frame_output(es_audio, &a1), VLC_TICK_INVALID);
        assert_eq!(sync.pending_pcr_count(), 0);
    }

    #[test]
    fn discontinuity_blocks_pre_discontinuity_output_frames() {
        let sync = VlcPcrSync::new();
        let es0 = sync.new_es_id().unwrap();

        let pre_disc = frame_with_dts(vlc_tick_from_ms(500), 0);
        let disc = frame_with_dts(vlc_tick_from_ms(100), VLC_FRAME_FLAG_DISCONTINUITY);

        sync.signal_frame(es0, &pre_disc);
        sync.signal_frame(es0, &disc);
        assert_eq!(
            sync.signal_pcr(vlc_tick_from_ms(110)).unwrap(),
            PcrSignalStatus::Queued
        );

        // Pre-discontinuity frame (500ms > discontinuity 100ms) must NOT trigger the PCR.
        assert_eq!(sync.signal_frame_output(es0, &pre_disc), VLC_TICK_INVALID);
        // Discontinuity frame itself triggers the queued PCR.
        assert_eq!(
            sync.signal_frame_output(es0, &disc),
            vlc_tick_from_ms(110)
        );
        assert_eq!(sync.pending_pcr_count(), 0);
    }

    #[test]
    fn es_id_reuse_after_deletion() {
        let sync = VlcPcrSync::new();
        let id0 = sync.new_es_id().unwrap();
        let id1 = sync.new_es_id().unwrap();
        assert_eq!((id0, id1), (0, 1));
        assert_eq!(sync.active_es_count(), 2);

        sync.del_es_id(id0).unwrap();
        assert_eq!(sync.active_es_count(), 1);

        let reused = sync.new_es_id().unwrap();
        assert_eq!(reused, 0);
        assert_eq!(sync.active_es_count(), 2);
    }
}
