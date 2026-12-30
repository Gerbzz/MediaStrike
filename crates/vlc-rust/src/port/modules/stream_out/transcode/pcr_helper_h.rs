//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/pcr_helper.h`.
//!
//! Provenance:
//! - Upstream file: `modules/stream_out/transcode/pcr_helper.h` (and its companion
//!   implementation contract in `modules/stream_out/transcode/pcr_helper.c` and
//!   `modules/stream_out/transcode/pcr_sync.h`).
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! The transcode PCR helper wraps a `pcr_sync` reference for processing units
//! (such as encoders or filter chains) that may alter frame timestamps or drop
//! frames. When the accumulated media time held inside the processing unit exceeds
//! `max_delay`, the oldest delayed frame is treated as dropped and a synthetic
//! PCR may be emitted to keep downstream synchronization advancing.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Status returned when signaling a PCR event into a `vlc_pcr_sync_t` backend
/// (`VLC_SUCCESS` vs. `VLC_PCR_SYNC_FORWARD_PCR`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PcrSyncSignalStatus {
    /// The PCR was queued because at least one ES still has frames in flight.
    Queued,
    /// No frames are pending ahead of this PCR, so it may be forwarded immediately
    /// (`VLC_PCR_SYNC_FORWARD_PCR`).
    ForwardImmediately,
}

/// Abstract `vlc_pcr_sync_t` synchronization backend required by
/// [`TranscodeTrackPcrHelper`].
///
/// Mirrors the ES-scoped operations declared in `pcr_sync.h`:
/// - `vlc_pcr_sync_NewESID`
/// - `vlc_pcr_sync_DelESID`
/// - `vlc_pcr_sync_SignalFrame`
/// - `vlc_pcr_sync_SignalFrameOutput`
pub trait PcrSync {
    /// Allocate a new elementary-stream identifier (`vlc_pcr_sync_NewESID`).
    fn new_es_id(&mut self) -> VlcResult<u32>;

    /// Release a previously allocated elementary-stream identifier (`vlc_pcr_sync_DelESID`).
    fn del_es_id(&mut self, id: u32);

    /// Signal a frame entering the processing unit (`vlc_pcr_sync_SignalFrame`).
    fn signal_frame(&mut self, id: u32, frame: &VlcFrame);

    /// Signal a frame leaving the processing unit and return the next following
    /// PCR if available, or [`VLC_TICK_INVALID`] otherwise
    /// (`vlc_pcr_sync_SignalFrameOutput`).
    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick;
}

impl<T: PcrSync + ?Sized> PcrSync for Box<T> {
    fn new_es_id(&mut self) -> VlcResult<u32> {
        (**self).new_es_id()
    }

    fn del_es_id(&mut self, id: u32) {
        (**self).del_es_id(id);
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        (**self).signal_frame(id, frame);
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        (**self).signal_frame_output(id, frame)
    }
}

impl<T: PcrSync + ?Sized> PcrSync for Rc<RefCell<T>> {
    fn new_es_id(&mut self) -> VlcResult<u32> {
        self.borrow_mut().new_es_id()
    }

    fn del_es_id(&mut self, id: u32) {
        self.borrow_mut().del_es_id(id);
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        self.borrow_mut().signal_frame(id, frame);
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        self.borrow_mut().signal_frame_output(id, frame)
    }
}

impl<T: PcrSync + ?Sized> PcrSync for Arc<Mutex<T>> {
    fn new_es_id(&mut self) -> VlcResult<u32> {
        self.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .new_es_id()
    }

    fn del_es_id(&mut self, id: u32) {
        self.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .del_es_id(id);
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        self.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .signal_frame(id, frame);
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        self.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .signal_frame_output(id, frame)
    }
}

#[derive(Debug, Clone)]
struct PendingPcrEntry {
    pcr: VlcTick,
    wait_es_dts: HashMap<u32, VlcTick>,
}

/// Self-contained pure-Rust `vlc_pcr_sync_t` coordinator implementing [`PcrSync`].
///
/// Tracks active ES tracks, their latest queued frame DTS, and pending PCR
/// events waiting for all active tracks to output frames up to the cached DTS.
#[derive(Debug, Default)]
pub struct VlcPcrSync {
    next_es_id: u32,
    es_last_input_dts: HashMap<u32, VlcTick>,
    pending_pcrs: VecDeque<PendingPcrEntry>,
}

impl VlcPcrSync {
    /// Allocate and initialize a new `VlcPcrSync` (`vlc_pcr_sync_New`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Signal a PCR event (`vlc_pcr_sync_SignalPCR`).
    ///
    /// Returns [`PcrSyncSignalStatus::ForwardImmediately`] when no ES track
    /// currently has frames waiting to catch up, or [`PcrSyncSignalStatus::Queued`]
    /// when the PCR is queued behind active ES tracks.
    pub fn signal_pcr(&mut self, pcr: VlcTick) -> VlcResult<PcrSyncSignalStatus> {
        if pcr == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg("PCR tick must not be invalid".into()));
        }

        let wait_es_dts: HashMap<u32, VlcTick> = self
            .es_last_input_dts
            .iter()
            .filter(|&(_, &dts)| dts != VLC_TICK_INVALID)
            .map(|(&id, &dts)| (id, dts))
            .collect();

        if wait_es_dts.is_empty() && self.pending_pcrs.is_empty() {
            return Ok(PcrSyncSignalStatus::ForwardImmediately);
        }

        self.pending_pcrs
            .push_back(PendingPcrEntry { pcr, wait_es_dts });
        Ok(PcrSyncSignalStatus::Queued)
    }

    /// Number of currently queued PCR events.
    pub fn pending_pcr_count(&self) -> usize {
        self.pending_pcrs.len()
    }
}

impl PcrSync for VlcPcrSync {
    fn new_es_id(&mut self) -> VlcResult<u32> {
        let start = self.next_es_id;
        loop {
            let candidate = self.next_es_id;
            self.next_es_id = self.next_es_id.wrapping_add(1);
            if !self.es_last_input_dts.contains_key(&candidate) {
                self.es_last_input_dts.insert(candidate, VLC_TICK_INVALID);
                return Ok(candidate);
            }
            if self.next_es_id == start {
                return Err(VlcError::NoMem);
            }
        }
    }

    fn del_es_id(&mut self, id: u32) {
        self.es_last_input_dts.remove(&id);
        for entry in &mut self.pending_pcrs {
            entry.wait_es_dts.remove(&id);
        }
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        if let Some(last_dts) = self.es_last_input_dts.get_mut(&id) {
            if frame.dts != VLC_TICK_INVALID {
                *last_dts = frame.dts;
            }
        }
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        if frame.dts != VLC_TICK_INVALID {
            for entry in &mut self.pending_pcrs {
                if let Some(&target_dts) = entry.wait_es_dts.get(&id) {
                    if frame.dts >= target_dts {
                        entry.wait_es_dts.remove(&id);
                    }
                }
            }
            if let Some(&last_input) = self.es_last_input_dts.get(&id) {
                if last_input != VLC_TICK_INVALID && frame.dts >= last_input {
                    self.es_last_input_dts.insert(id, VLC_TICK_INVALID);
                }
            }
        }

        if let Some(front) = self.pending_pcrs.front() {
            if front.wait_es_dts.is_empty() {
                if let Some(ready) = self.pending_pcrs.pop_front() {
                    return ready.pcr;
                }
            }
        }

        VLC_TICK_INVALID
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct DelayedFrameData {
    length: VlcTick,
    dts: VlcTick,
    media_time: VlcTick,
}

/// Per-track PCR synchronization helper for transcode processing units
/// (`transcode_track_pcr_helper_t`).
///
/// Tracks the media time held inside an asynchronous processing unit (such as a
/// filter chain or encoder) up to `max_delay`, detects dropped frames when the
/// held duration exceeds `max_delay`, and synthesizes or clamps outgoing PCRs
/// when timestamps are altered.
#[derive(Debug)]
pub struct TranscodeTrackPcrHelper<S: PcrSync> {
    max_delay: VlcTick,
    /// Represents the media time held by the frame processing unit.
    held_media_time: VlcTick,
    input_media_time: VlcTick,
    last_dts_output: VlcTick,
    delayed_frames_data: VecDeque<DelayedFrameData>,
    sync_ref: S,
    pcr_sync_es_id: u32,
}

/// Type alias matching upstream `transcode_track_pcr_helper_t`.
pub type TranscodeTrackPcrHelperT<S> = TranscodeTrackPcrHelper<S>;

impl<S: PcrSync> TranscodeTrackPcrHelper<S> {
    /// Allocate a new PCR helper (`transcode_track_pcr_helper_New`).
    ///
    /// Registers a new ES ID on `sync_ref` and initializes delay tracking with
    /// `max_delay`.
    pub fn new(mut sync_ref: S, max_delay: VlcTick) -> VlcResult<Self> {
        let pcr_sync_es_id = sync_ref.new_es_id()?;
        Ok(Self {
            max_delay,
            held_media_time: 0,
            input_media_time: 0,
            last_dts_output: VLC_TICK_INVALID,
            delayed_frames_data: VecDeque::new(),
            sync_ref,
            pcr_sync_es_id,
        })
    }

    /// Delete and release the helper (`transcode_track_pcr_helper_Delete`).
    ///
    /// Dropping the helper also deregisters its ES ID automatically via [`Drop`].
    pub fn delete(self) {
        drop(self);
    }

    /// Configured maximum delay allowed before assuming a frame was dropped.
    pub fn max_delay(&self) -> VlcTick {
        self.max_delay
    }

    /// Media time currently held by the frame processing unit.
    pub fn held_media_time(&self) -> VlcTick {
        self.held_media_time
    }

    /// Cumulative input media time seen by this helper.
    pub fn input_media_time(&self) -> VlcTick {
        self.input_media_time
    }

    /// Last DTS observed at the output of the processing unit.
    pub fn last_dts_output(&self) -> VlcTick {
        self.last_dts_output
    }

    /// ES ID assigned to this helper by the `pcr_sync` backend.
    pub fn es_id(&self) -> u32 {
        self.pcr_sync_es_id
    }

    /// Number of entering frames currently tracked as delayed in the unit.
    pub fn delayed_frame_count(&self) -> usize {
        self.delayed_frames_data.len()
    }

    /// Borrow the underlying `pcr_sync` backend.
    pub fn sync_ref(&self) -> &S {
        &self.sync_ref
    }

    /// Mutably borrow the underlying `pcr_sync` backend.
    pub fn sync_ref_mut(&mut self) -> &mut S {
        &mut self.sync_ref
    }

    fn get_frame_pcr(&mut self, frame_dts: VlcTick) -> VlcTick {
        let mut pcr = VLC_TICK_INVALID;
        let mut fake_frame = VlcFrame::new(Vec::new());
        fake_frame.dts = frame_dts;

        loop {
            let it = self
                .sync_ref
                .signal_frame_output(self.pcr_sync_es_id, &fake_frame);
            if it == VLC_TICK_INVALID {
                break;
            }
            pcr = it;
        }
        pcr
    }

    /// Signal a frame input to the processing unit
    /// (`transcode_track_pcr_helper_SignalEnteringFrame`).
    ///
    /// Returns `Ok(dropped_frame_pcr)` where `dropped_frame_pcr` contains a
    /// synthesized PCR if an older frame exceeded `max_delay` and was assumed
    /// dropped, or [`VLC_TICK_INVALID`] otherwise.
    pub fn signal_entering_frame(&mut self, frame: &VlcFrame) -> VlcResult<VlcTick> {
        self.input_media_time += frame.length;
        self.held_media_time += frame.length;

        let bdata = DelayedFrameData {
            length: frame.length,
            dts: frame.dts,
            media_time: self.input_media_time,
        };

        self.sync_ref.signal_frame(self.pcr_sync_es_id, frame);
        self.delayed_frames_data.push_back(bdata);

        // Exceeding `max_delay` indicates a frame was dropped in the processing unit;
        // evict the oldest delayed frame and synthesize/forward a PCR to keep the stream moving.
        if self.held_media_time > self.max_delay {
            let first_bdata = self
                .delayed_frames_data
                .pop_front()
                .ok_or_else(|| VlcError::Generic("missing delayed frame entry".into()))?;

            let pcr = self.get_frame_pcr(first_bdata.dts);
            let dropped_frame_pcr = if self.last_dts_output == VLC_TICK_INVALID {
                pcr
            } else {
                self.last_dts_output.min(first_bdata.dts)
            };

            self.held_media_time -= first_bdata.length;
            Ok(dropped_frame_pcr)
        } else {
            Ok(VLC_TICK_INVALID)
        }
    }

    /// Signal a frame output from the processing unit
    /// (`transcode_track_pcr_helper_SignalLeavingFrame`).
    ///
    /// Returns `Ok(pcr)` with the following PCR to forward (clamped to `frame.dts`
    /// if the output timestamp was altered), or [`VLC_TICK_INVALID`] if no PCR
    /// follows this frame. Returns `Err(VlcError::Generic(_))` on a fatal frame
    /// mismatch (leaving frame signaled when no delayed frames remain).
    pub fn signal_leaving_frame(&mut self, frame: &VlcFrame) -> VlcResult<VlcTick> {
        if self.delayed_frames_data.is_empty() {
            return Err(VlcError::Generic(
                "signal_leaving_frame called with empty delayed frame queue".into(),
            ));
        }

        let mut pcr = VLC_TICK_INVALID;
        self.last_dts_output = frame.dts;

        self.held_media_time -= frame.length;
        let output_media_time = self.input_media_time - self.held_media_time;

        while let Some(&frame_data) = self.delayed_frames_data.front() {
            if output_media_time < frame_data.media_time {
                break;
            }

            let current_pcr = self.get_frame_pcr(frame_data.dts);
            if current_pcr != VLC_TICK_INVALID {
                pcr = current_pcr;
            }

            self.delayed_frames_data.pop_front();
        }

        if pcr != VLC_TICK_INVALID {
            pcr = pcr.min(frame.dts);
        }

        Ok(pcr)
    }
}

impl<S: PcrSync> Drop for TranscodeTrackPcrHelper<S> {
    fn drop(&mut self) {
        self.delayed_frames_data.clear();
        self.sync_ref.del_es_id(self.pcr_sync_es_id);
    }
}

/// C-API compatible constructor wrapper for [`TranscodeTrackPcrHelper::new`].
pub fn transcode_track_pcr_helper_new<S: PcrSync>(
    sync_ref: S,
    max_delay: VlcTick,
) -> VlcResult<TranscodeTrackPcrHelper<S>> {
    TranscodeTrackPcrHelper::new(sync_ref, max_delay)
}

/// C-API compatible destructor wrapper for [`TranscodeTrackPcrHelper::delete`].
pub fn transcode_track_pcr_helper_delete<S: PcrSync>(helper: TranscodeTrackPcrHelper<S>) {
    helper.delete();
}

/// C-API compatible wrapper for [`TranscodeTrackPcrHelper::signal_entering_frame`].
pub fn transcode_track_pcr_helper_signal_entering_frame<S: PcrSync>(
    helper: &mut TranscodeTrackPcrHelper<S>,
    frame: &VlcFrame,
    dropped_frame_pcr: &mut VlcTick,
) -> VlcResult<()> {
    let pcr = helper.signal_entering_frame(frame)?;
    *dropped_frame_pcr = pcr;
    Ok(())
}

/// C-API compatible wrapper for [`TranscodeTrackPcrHelper::signal_leaving_frame`].
pub fn transcode_track_pcr_helper_signal_leaving_frame<S: PcrSync>(
    helper: &mut TranscodeTrackPcrHelper<S>,
    frame: &VlcFrame,
    pcr: &mut VlcTick,
) -> VlcResult<()> {
    let out = helper.signal_leaving_frame(frame)?;
    *pcr = out;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_frame(dts: VlcTick, length: VlcTick) -> VlcFrame {
        let mut frame = VlcFrame::new(Vec::new());
        frame.dts = dts;
        frame.pts = dts;
        frame.length = length;
        frame
    }

    #[test]
    fn normal_enter_and_leave_forwards_synced_pcr() {
        let sync = Rc::new(RefCell::new(VlcPcrSync::new()));
        let mut helper =
            transcode_track_pcr_helper_new(Rc::clone(&sync), vlc_tick_from_ms(100)).unwrap();

        assert_eq!(
            sync.borrow_mut().signal_pcr(VLC_TICK_0 + 50).unwrap(),
            PcrSyncSignalStatus::ForwardImmediately
        );

        let f1 = make_frame(VLC_TICK_0 + 100, vlc_tick_from_ms(20));
        let mut dropped = VLC_TICK_INVALID;
        transcode_track_pcr_helper_signal_entering_frame(&mut helper, &f1, &mut dropped).unwrap();
        assert_eq!(dropped, VLC_TICK_INVALID);
        assert_eq!(helper.delayed_frame_count(), 1);

        assert_eq!(
            sync.borrow_mut().signal_pcr(VLC_TICK_0 + 95).unwrap(),
            PcrSyncSignalStatus::Queued
        );

        let mut out_pcr = VLC_TICK_INVALID;
        transcode_track_pcr_helper_signal_leaving_frame(&mut helper, &f1, &mut out_pcr).unwrap();
        assert_eq!(out_pcr, VLC_TICK_0 + 95);
        assert_eq!(helper.held_media_time(), 0);
        assert_eq!(helper.delayed_frame_count(), 0);
    }

    #[test]
    fn altered_output_timestamp_clamps_forwarded_pcr() {
        let sync = Rc::new(RefCell::new(VlcPcrSync::new()));
        let mut helper = TranscodeTrackPcrHelper::new(Rc::clone(&sync), vlc_tick_from_ms(100))
            .expect("helper allocation");

        let f_in = make_frame(VLC_TICK_0 + 200, vlc_tick_from_ms(20));
        assert_eq!(helper.signal_entering_frame(&f_in).unwrap(), VLC_TICK_INVALID);
        assert_eq!(
            sync.borrow_mut().signal_pcr(VLC_TICK_0 + 250).unwrap(),
            PcrSyncSignalStatus::Queued
        );

        // Processing unit shifts the leaving frame DTS earlier than the queued PCR.
        let f_out = make_frame(VLC_TICK_0 + 180, vlc_tick_from_ms(20));
        let out_pcr = helper.signal_leaving_frame(&f_out).unwrap();
        assert_eq!(out_pcr, VLC_TICK_0 + 180);
    }

    #[test]
    fn exceeding_max_delay_detects_dropped_frame_and_synthesizes_pcr() {
        let sync = Rc::new(RefCell::new(VlcPcrSync::new()));
        let mut helper = TranscodeTrackPcrHelper::new(Rc::clone(&sync), vlc_tick_from_ms(30))
            .expect("helper allocation");

        // Frame 1 enters and stays within max_delay (20ms <= 30ms).
        let f1 = make_frame(VLC_TICK_0 + 1_000, vlc_tick_from_ms(20));
        assert_eq!(helper.signal_entering_frame(&f1).unwrap(), VLC_TICK_INVALID);
        assert_eq!(
            sync.borrow_mut().signal_pcr(VLC_TICK_0 + 1_500).unwrap(),
            PcrSyncSignalStatus::Queued
        );

        // Frame 2 enters without frame 1 leaving (40ms > 30ms), triggering drop recovery.
        let f2 = make_frame(VLC_TICK_0 + 21_000, vlc_tick_from_ms(20));
        let dropped_pcr = helper.signal_entering_frame(&f2).unwrap();
        assert_eq!(dropped_pcr, VLC_TICK_0 + 1_500);
        assert_eq!(helper.held_media_time(), vlc_tick_from_ms(20));
        assert_eq!(helper.delayed_frame_count(), 1);

        // Frame 2 leaves normally after setting last_dts_output.
        let out_pcr = helper.signal_leaving_frame(&f2).unwrap();
        assert_eq!(out_pcr, VLC_TICK_INVALID);

        // Frame 3 + Frame 4 exceed max_delay again; now last_dts_output is used for min().
        let f3 = make_frame(VLC_TICK_0 + 41_000, vlc_tick_from_ms(20));
        let f4 = make_frame(VLC_TICK_0 + 61_000, vlc_tick_from_ms(20));
        assert_eq!(helper.signal_entering_frame(&f3).unwrap(), VLC_TICK_INVALID);
        let dropped_pcr_2 = helper.signal_entering_frame(&f4).unwrap();
        assert_eq!(dropped_pcr_2, VLC_TICK_0 + 21_000);
    }

    #[test]
    fn leaving_frame_without_entering_frame_returns_generic_error() {
        let sync = VlcPcrSync::new();
        let mut helper = TranscodeTrackPcrHelper::new(sync, vlc_tick_from_ms(50)).unwrap();
        let f_unexpected = make_frame(VLC_TICK_0 + 500, vlc_tick_from_ms(10));

        let err = helper.signal_leaving_frame(&f_unexpected).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
