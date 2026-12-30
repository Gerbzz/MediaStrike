//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/pcr_helper.c`
//! (and its interface contract in `modules/stream_out/transcode/pcr_helper.h`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! Ported under the upstream GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Abstraction of `vlc_pcr_sync_t` (`modules/stream_out/transcode/pcr_sync.h`)
/// required by [`TranscodeTrackPcrHelper`].
pub trait PcrSync {
    /// Allocate a new elementary-stream ID (`vlc_pcr_sync_NewESID`).
    fn new_es_id(&mut self) -> VlcResult<u32>;

    /// Delete a previously allocated elementary-stream ID (`vlc_pcr_sync_DelESID`).
    fn del_es_id(&mut self, id: u32);

    /// Signal an input frame entering the processing unit (`vlc_pcr_sync_SignalFrame`).
    fn signal_frame(&mut self, id: u32, frame: &VlcFrame);

    /// Signal an output frame leaving the processing unit and return the next
    /// following PCR if available, or `VLC_TICK_INVALID` otherwise
    /// (`vlc_pcr_sync_SignalFrameOutput`).
    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick;
}

impl<T: PcrSync + ?Sized> PcrSync for &mut T {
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

impl<T: PcrSync> PcrSync for Rc<RefCell<T>> {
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

impl<T: PcrSync> PcrSync for Arc<Mutex<T>> {
    fn new_es_id(&mut self) -> VlcResult<u32> {
        self.lock().unwrap_or_else(|e| e.into_inner()).new_es_id()
    }

    fn del_es_id(&mut self, id: u32) {
        self.lock().unwrap_or_else(|e| e.into_inner()).del_es_id(id);
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
        self.lock()
            .unwrap_or_else(|e| e.into_inner())
            .signal_frame(id, frame);
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
        self.lock()
            .unwrap_or_else(|e| e.into_inner())
            .signal_frame_output(id, frame)
    }
}

/// Per-frame timing snapshot queued while a frame is held inside the processing
/// unit (`delayed_frame_data_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelayedFrameData {
    pub length: VlcTick,
    pub dts: VlcTick,
    pub media_time: VlcTick,
}

/// Upstream C typedef alias for [`DelayedFrameData`].
pub type delayed_frame_data_t = DelayedFrameData;

/// Transcode track PCR helper (`struct transcode_track_pcr_helper`).
///
/// Wraps a `PcrSync` reference for processing units (encoders, filter chains)
/// that may alter frame timestamps or drop frames. Tracks media time held by
/// the unit and synthesizes a PCR when `max_delay` is exceeded.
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

/// Upstream C typedef alias for [`TranscodeTrackPcrHelper`].
pub type transcode_track_pcr_helper_t<S> = TranscodeTrackPcrHelper<S>;

impl<S: PcrSync> TranscodeTrackPcrHelper<S> {
    /// Allocate and initialize a new PCR helper (`transcode_track_pcr_helper_New`).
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

    /// Explicitly delete and release the helper (`transcode_track_pcr_helper_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Maximum frame delay configured for the processing unit.
    pub fn max_delay(&self) -> VlcTick {
        self.max_delay
    }

    /// Media time currently held by the processing unit.
    pub fn held_media_time(&self) -> VlcTick {
        self.held_media_time
    }

    /// Cumulative input media time observed by this helper.
    pub fn input_media_time(&self) -> VlcTick {
        self.input_media_time
    }

    /// Most recent output frame DTS, or `VLC_TICK_INVALID` if none has left yet.
    pub fn last_dts_output(&self) -> VlcTick {
        self.last_dts_output
    }

    /// Elementary-stream ID registered with `sync_ref`.
    pub fn es_id(&self) -> u32 {
        self.pcr_sync_es_id
    }

    /// Number of delayed frame records currently queued.
    pub fn delayed_frames_len(&self) -> usize {
        self.delayed_frames_data.len()
    }

    /// Borrow the underlying `PcrSync` instance.
    pub fn sync_ref(&self) -> &S {
        &self.sync_ref
    }

    /// Mutably borrow the underlying `PcrSync` instance.
    pub fn sync_ref_mut(&mut self) -> &mut S {
        &mut self.sync_ref
    }

    /// Drain all available PCRs for `frame_dts` and return the latest valid one
    /// (`transcode_track_pcr_helper_GetFramePCR`).
    fn get_frame_pcr(&mut self, frame_dts: VlcTick) -> VlcTick {
        let mut pcr = VLC_TICK_INVALID;

        // `vlc_pcr_sync_SignalFrameOutput` only needs DTS for now; passing a
        // synthetic frame with only `dts` populated matches upstream.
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

    /// Signal a frame entering the processing unit
    /// (`transcode_track_pcr_helper_SignalEnteringFrame`).
    ///
    /// Returns a synthesized PCR/timestamp if `held_media_time > max_delay`
    /// indicates a dropped frame, or `VLC_TICK_INVALID` otherwise.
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

        // Something went wrong in the delaying unit.
        // Exceeding this limit usually means the frame was dropped. So in our case,
        // act like it went through.
        if self.held_media_time > self.max_delay {
            let first_bdata = self
                .delayed_frames_data
                .pop_front()
                .expect("delayed_frames_data must be non-empty after push_back");

            let pcr = self.get_frame_pcr(first_bdata.dts);
            let dropped_frame_ts = if self.last_dts_output == VLC_TICK_INVALID {
                pcr
            } else {
                self.last_dts_output.min(first_bdata.dts)
            };

            self.held_media_time -= first_bdata.length;
            Ok(dropped_frame_ts)
        } else {
            Ok(VLC_TICK_INVALID)
        }
    }

    /// Signal a frame leaving the processing unit
    /// (`transcode_track_pcr_helper_SignalLeavingFrame`).
    ///
    /// Returns the following PCR to forward (clamped by `frame.dts`), or
    /// `VLC_TICK_INVALID` if no PCR follows. Returns `VlcError::Generic` if
    /// no delayed frames are tracked.
    pub fn signal_leaving_frame(&mut self, frame: &VlcFrame) -> VlcResult<VlcTick> {
        let mut pcr = VLC_TICK_INVALID;

        if self.delayed_frames_data.is_empty() {
            return Err(VlcError::Generic(
                "no delayed frames in transcode track PCR helper".to_string(),
            ));
        }

        self.last_dts_output = frame.dts;

        self.held_media_time -= frame.length;
        let output_media_time = self.input_media_time - self.held_media_time;

        while let Some(frame_data) = self.delayed_frames_data.front() {
            if output_media_time < frame_data.media_time {
                break;
            }

            let dts = frame_data.dts;
            let _ = self.delayed_frames_data.pop_front();

            let current_pcr = self.get_frame_pcr(dts);
            if current_pcr != VLC_TICK_INVALID {
                pcr = current_pcr;
            }
        }

        if pcr != VLC_TICK_INVALID {
            pcr = frame.dts.min(pcr);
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

/// C-compatible wrapper for [`TranscodeTrackPcrHelper::new`].
pub fn transcode_track_pcr_helper_New<S: PcrSync>(
    sync_ref: S,
    max_delay: VlcTick,
) -> VlcResult<TranscodeTrackPcrHelper<S>> {
    TranscodeTrackPcrHelper::new(sync_ref, max_delay)
}

/// C-compatible wrapper for [`TranscodeTrackPcrHelper::delete`].
pub fn transcode_track_pcr_helper_Delete<S: PcrSync>(
    pcr_helper: TranscodeTrackPcrHelper<S>,
) {
    pcr_helper.delete();
}

/// C-compatible wrapper for [`TranscodeTrackPcrHelper::signal_entering_frame`].
pub fn transcode_track_pcr_helper_SignalEnteringFrame<S: PcrSync>(
    pcr_helper: &mut TranscodeTrackPcrHelper<S>,
    frame: &VlcFrame,
) -> VlcResult<VlcTick> {
    pcr_helper.signal_entering_frame(frame)
}

/// C-compatible wrapper for [`TranscodeTrackPcrHelper::signal_leaving_frame`].
pub fn transcode_track_pcr_helper_SignalLeavingFrame<S: PcrSync>(
    pcr_helper: &mut TranscodeTrackPcrHelper<S>,
    frame: &VlcFrame,
) -> VlcResult<VlcTick> {
    pcr_helper.signal_leaving_frame(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockPcrSync {
        fail_new_es: bool,
        next_id: u32,
        active_ids: Vec<u32>,
        deleted_ids: Vec<u32>,
        signaled_in_dts: Vec<(u32, VlcTick)>,
        signaled_out_dts: Vec<(u32, VlcTick)>,
        /// For each queried output DTS, emit this queue of PCRs before returning
        /// `VLC_TICK_INVALID`.
        pcr_schedule: VecDeque<(VlcTick, VecDeque<VlcTick>)>,
    }

    impl MockPcrSync {
        fn push_pcrs_for_dts(&mut self, trigger_dts: VlcTick, pcrs: &[VlcTick]) {
            self.pcr_schedule
                .push_back((trigger_dts, pcrs.iter().copied().collect()));
        }
    }

    impl PcrSync for MockPcrSync {
        fn new_es_id(&mut self) -> VlcResult<u32> {
            if self.fail_new_es {
                return Err(VlcError::NoMem);
            }
            self.next_id += 1;
            let id = self.next_id;
            self.active_ids.push(id);
            Ok(id)
        }

        fn del_es_id(&mut self, id: u32) {
            self.active_ids.retain(|&x| x != id);
            self.deleted_ids.push(id);
        }

        fn signal_frame(&mut self, id: u32, frame: &VlcFrame) {
            self.signaled_in_dts.push((id, frame.dts));
        }

        fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcTick {
            self.signaled_out_dts.push((id, frame.dts));
            if let Some((trigger_dts, queue)) = self.pcr_schedule.front_mut() {
                if frame.dts >= *trigger_dts {
                    if let Some(pcr) = queue.pop_front() {
                        return pcr;
                    }
                    self.pcr_schedule.pop_front();
                }
            }
            VLC_TICK_INVALID
        }
    }

    fn make_frame(dts: VlcTick, length: VlcTick) -> VlcFrame {
        let mut f = VlcFrame::new(Vec::new());
        f.dts = dts;
        f.pts = dts;
        f.length = length;
        f
    }

    #[test]
    fn new_and_delete_lifecycle() {
        let mut fail_sync = MockPcrSync {
            fail_new_es: true,
            ..Default::default()
        };
        let err = transcode_track_pcr_helper_New(&mut fail_sync, 100).unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert!(fail_sync.deleted_ids.is_empty());

        let sync = Rc::new(RefCell::new(MockPcrSync::default()));
        let helper = transcode_track_pcr_helper_New(Rc::clone(&sync), 500).unwrap();
        assert_eq!(helper.es_id(), 1);
        assert_eq!(helper.max_delay(), 500);
        assert_eq!(helper.held_media_time(), 0);
        assert_eq!(helper.input_media_time(), 0);
        assert_eq!(helper.last_dts_output(), VLC_TICK_INVALID);
        assert_eq!(sync.borrow().active_ids, vec![1]);

        transcode_track_pcr_helper_Delete(helper);
        assert!(sync.borrow().active_ids.is_empty());
        assert_eq!(sync.borrow().deleted_ids, vec![1]);
    }

    #[test]
    fn leaving_empty_helper_returns_generic_error() {
        let sync = MockPcrSync::default();
        let mut helper = TranscodeTrackPcrHelper::new(sync, 100).unwrap();
        let out = make_frame(1_000, 40);
        let err = transcode_track_pcr_helper_SignalLeavingFrame(&mut helper, &out).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn entering_and_leaving_drains_pcrs_and_clamps_to_frame_dts() {
        let mut sync = MockPcrSync::default();
        sync.push_pcrs_for_dts(1_000, &[1_010, 1_050]);
        let mut helper = TranscodeTrackPcrHelper::new(sync, 200).unwrap();

        let in1 = make_frame(1_000, 40);
        let in2 = make_frame(1_040, 40);
        assert_eq!(
            transcode_track_pcr_helper_SignalEnteringFrame(&mut helper, &in1).unwrap(),
            VLC_TICK_INVALID
        );
        assert_eq!(
            transcode_track_pcr_helper_SignalEnteringFrame(&mut helper, &in2).unwrap(),
            VLC_TICK_INVALID
        );
        assert_eq!(helper.delayed_frames_len(), 2);

        // Output frame has dts = 1_030 < latest drained PCR (1_050), so result is clamped to 1_030.
        let out1 = make_frame(1_030, 40);
        let pcr = transcode_track_pcr_helper_SignalLeavingFrame(&mut helper, &out1).unwrap();
        assert_eq!(pcr, 1_030);
        assert_eq!(helper.last_dts_output(), 1_030);
        assert_eq!(helper.held_media_time(), 40);
        assert_eq!(helper.delayed_frames_len(), 1);
    }

    #[test]
    fn exceeding_max_delay_synthesizes_dropped_frame_timestamp() {
        let mut sync = MockPcrSync::default();
        sync.push_pcrs_for_dts(1_000, &[995]);
        sync.push_pcrs_for_dts(1_060, &[1_055]);
        let mut helper = TranscodeTrackPcrHelper::new(sync, 100).unwrap();

        // First frame stays within max_delay.
        let f1 = make_frame(1_000, 60);
        assert_eq!(helper.signal_entering_frame(&f1).unwrap(), VLC_TICK_INVALID);

        // Second frame pushes held_media_time to 120 > 100; last_dts_output is invalid -> returns PCR 995.
        let f2 = make_frame(1_060, 60);
        assert_eq!(helper.signal_entering_frame(&f2).unwrap(), 995);
        assert_eq!(helper.held_media_time(), 60);
        assert_eq!(helper.delayed_frames_len(), 1);

        // Leave a short frame so last_dts_output becomes 1_050 while f2 remains queued (held = 50).
        let out = make_frame(1_050, 10);
        assert_eq!(helper.signal_leaving_frame(&out).unwrap(), VLC_TICK_INVALID);
        assert_eq!(helper.last_dts_output(), 1_050);

        // Next frame pushes held_media_time to 110 > 100; last_dts_output (1_050) < first_bdata.dts (1_060).
        let f3 = make_frame(1_120, 60);
        assert_eq!(helper.signal_entering_frame(&f3).unwrap(), 1_050);
    }

    #[test]
    fn leaving_frame_drains_multiple_input_frames_by_media_time() {
        let mut sync = MockPcrSync::default();
        sync.push_pcrs_for_dts(1_000, &[1_005]);
        sync.push_pcrs_for_dts(1_020, &[1_025]);
        let mut helper = TranscodeTrackPcrHelper::new(sync, 500).unwrap();

        helper
            .signal_entering_frame(&make_frame(1_000, 20))
            .unwrap();
        helper
            .signal_entering_frame(&make_frame(1_020, 20))
            .unwrap();
        helper
            .signal_entering_frame(&make_frame(1_040, 20))
            .unwrap();

        // Leaving frame of length 40 advances output_media_time to 40, draining f1 (20) and f2 (40).
        let out = make_frame(1_035, 40);
        let pcr = helper.signal_leaving_frame(&out).unwrap();
        assert_eq!(pcr, 1_025);
        assert_eq!(helper.delayed_frames_len(), 1);
        assert_eq!(helper.held_media_time(), 20);
    }
}
