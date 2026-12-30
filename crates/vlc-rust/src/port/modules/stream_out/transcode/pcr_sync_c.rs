//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/pcr_sync.c`
//! (and its public contract in `modules/stream_out/transcode/pcr_sync.h`).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Frame discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY` from `include/vlc_frame.h`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;

/// C-compatible status code returned by `signal_pcr` when the PCR can be directly forwarded
/// (`VLC_PCR_SYNC_FORWARD_PCR = -EAGAIN`).
pub const VLC_PCR_SYNC_FORWARD_PCR: i32 = -11;

/// Outcome of signaling a PCR event to [`VlcPcrSync`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PcrSignalStatus {
    /// PCR event was queued and will be released once matching frames are output.
    Queued,
    /// No frames are pending across active ES streams; the caller may forward the PCR immediately.
    ForwardPcr,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct EsDtsEntry {
    dts: VlcTick,
    passed: bool,
    discontinuity: VlcTick,
}

#[derive(Debug, Clone)]
struct PcrEvent {
    id: u64,
    pcr: VlcTick,
    es_last_dts_entries: Vec<Option<EsDtsEntry>>,
    entries_left: usize,
    no_frame_before: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
struct PcrSyncInner {
    pcr_events: VecDeque<PcrEvent>,
    es_data: Vec<EsData>,
    next_event_id: u64,
}

impl PcrSyncInner {
    fn should_fast_forward_pcr(&self) -> bool {
        for es in &self.es_data {
            if !es.is_deleted && es.last_output_dts != es.last_input_dts {
                return false;
            }
        }
        self.pcr_events.is_empty()
    }

    fn had_frame_input_since_last_pcr(&self) -> bool {
        let Some(pcr_event) = self.pcr_events.back() else {
            return true;
        };

        for (i, curr) in self.es_data.iter().enumerate() {
            if curr.is_deleted || curr.last_input_dts == VLC_TICK_INVALID {
                continue;
            }

            match pcr_event.es_last_dts_entries.get(i).and_then(|e| e.as_ref()) {
                Some(entry) => {
                    if curr.last_input_dts != entry.dts {
                        return true;
                    }
                }
                None => return true,
            }
        }

        false
    }

    fn signal_pcr_locked(&mut self, pcr: VlcTick) -> PcrSignalStatus {
        if self.should_fast_forward_pcr() {
            return PcrSignalStatus::ForwardPcr;
        }

        let no_frame_before = !self.had_frame_input_since_last_pcr();

        let mut entries = Vec::with_capacity(self.es_data.len());
        let mut entries_left = 0usize;

        for data in &mut self.es_data {
            if !data.is_deleted {
                entries.push(Some(EsDtsEntry {
                    dts: data.last_input_dts,
                    passed: false,
                    discontinuity: data.discontinuity,
                }));
                if data.last_input_dts != VLC_TICK_INVALID {
                    entries_left += 1;
                }
                // Consume the pending discontinuity marker once snapshotted into this PCR event.
                data.discontinuity = VLC_TICK_INVALID;
            } else {
                entries.push(None);
            }
        }

        let event_id = self.next_event_id;
        self.next_event_id = self.next_event_id.wrapping_add(1);

        self.pcr_events.push_back(PcrEvent {
            id: event_id,
            pcr,
            es_last_dts_entries: entries,
            entries_left,
            no_frame_before,
        });

        PcrSignalStatus::Queued
    }

    fn signal_frame(&mut self, id: u32, frame: &VlcFrame) -> VlcResult<()> {
        let idx = id as usize;
        let data = self
            .es_data
            .get_mut(idx)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown ES id {id}")))?;
        if data.is_deleted {
            return Err(VlcError::InvalidArg(format!("deleted ES id {id}")));
        }

        if frame.dts != VLC_TICK_INVALID {
            data.last_input_dts = frame.dts;
        }
        if (frame.flags & VLC_FRAME_FLAG_DISCONTINUITY) != 0 {
            if frame.dts == VLC_TICK_INVALID {
                return Err(VlcError::InvalidArg(
                    "discontinuity frame must carry a valid DTS".to_string(),
                ));
            }
            data.discontinuity = frame.dts;
        }

        Ok(())
    }

    fn new_es_id(&mut self) -> VlcResult<u32> {
        for (i, slot) in self.es_data.iter_mut().enumerate() {
            if slot.is_deleted {
                *slot = EsData::new();
                return u32::try_from(i)
                    .map_err(|_| VlcError::Generic("ES id overflow".to_string()));
            }
        }

        let idx = self.es_data.len();
        let id = u32::try_from(idx).map_err(|_| VlcError::NoMem)?;
        self.es_data.push(EsData::new());
        Ok(id)
    }

    fn del_es_id(&mut self, id: u32) -> VlcResult<()> {
        let idx = id as usize;
        let slot = self
            .es_data
            .get_mut(idx)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown ES id {id}")))?;
        slot.is_deleted = true;
        Ok(())
    }

    fn signal_frame_output(&mut self, id: u32, frame: &VlcFrame) -> VlcResult<VlcTick> {
        let idx = id as usize;
        if idx >= self.es_data.len() || self.es_data[idx].is_deleted {
            return Err(VlcError::InvalidArg(format!("invalid or deleted ES id {id}")));
        }

        self.es_data[idx].last_output_dts = frame.dts;

        let target_pos = match self.es_data[idx].last_pcr_event_id {
            Some(ev_id) => self
                .pcr_events
                .iter()
                .position(|ev| ev.id == ev_id)
                .or_else(|| (!self.pcr_events.is_empty()).then_some(0)),
            None => (!self.pcr_events.is_empty()).then_some(0),
        };

        let Some(pos) = target_pos else {
            return Ok(VLC_TICK_INVALID);
        };

        let next_event_id = self.pcr_events.get(pos + 1).map(|ev| ev.id);
        let pcr = self.pcr_events[pos].pcr;

        let should_remove = {
            let pcr_event = &mut self.pcr_events[pos];
            if pcr_event.no_frame_before {
                self.es_data[idx].last_pcr_event_id = next_event_id;
                true
            } else {
                if pcr_event.entries_left == 0 {
                    return Err(VlcError::Generic(
                        "pcr_event has zero entries_left with no_frame_before=false".to_string(),
                    ));
                }

                let Some(dts_entry) = pcr_event
                    .es_last_dts_entries
                    .get_mut(idx)
                    .and_then(|entry| entry.as_mut())
                else {
                    return Ok(VLC_TICK_INVALID);
                };

                if dts_entry.discontinuity != VLC_TICK_INVALID
                    && frame.dts > dts_entry.discontinuity
                {
                    return Ok(VLC_TICK_INVALID);
                }

                if frame.dts < dts_entry.dts {
                    return Ok(VLC_TICK_INVALID);
                }

                if dts_entry.passed {
                    return Ok(VLC_TICK_INVALID);
                }

                dts_entry.passed = true;
                self.es_data[idx].last_pcr_event_id = next_event_id;
                pcr_event.entries_left -= 1;
                pcr_event.entries_left == 0
            }
        };

        if should_remove {
            self.pcr_events.remove(pos);
            Ok(pcr)
        } else {
            Ok(VLC_TICK_INVALID)
        }
    }
}

/// Thread-safe PCR synchronization state (`vlc_pcr_sync_t`).
///
/// Tracks per-ES input/output DTS values and queues PCR events so that PCRs
/// bypassing an asynchronous frame-processing unit are released only after the
/// corresponding frames have exited the unit.
#[derive(Debug, Default)]
pub struct VlcPcrSync {
    inner: Mutex<PcrSyncInner>,
}

impl VlcPcrSync {
    /// Allocate and initialize a new `VlcPcrSync`.
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_inner(&self) -> VlcResult<std::sync::MutexGuard<'_, PcrSyncInner>> {
        self.inner
            .lock()
            .map_err(|_| VlcError::Generic("vlc_pcr_sync mutex poisoned".to_string()))
    }

    /// Create a new ES ID for frame input/output tracking.
    pub fn new_es_id(&self) -> VlcResult<u32> {
        self.lock_inner()?.new_es_id()
    }

    /// Mark an ES ID as deleted so its slot can be reused later.
    pub fn del_es_id(&self, id: u32) -> VlcResult<()> {
        self.lock_inner()?.del_es_id(id)
    }

    /// Signal a frame entering the asynchronous frame-processing unit.
    pub fn signal_frame(&self, id: u32, frame: &VlcFrame) -> VlcResult<()> {
        self.lock_inner()?.signal_frame(id, frame)
    }

    /// Signal a frame exiting the asynchronous frame-processing unit.
    ///
    /// Returns the following PCR to forward, or [`VLC_TICK_INVALID`] if no PCR
    /// is ready to be released after this frame.
    pub fn signal_frame_output(&self, id: u32, frame: &VlcFrame) -> VlcResult<VlcTick> {
        self.lock_inner()?.signal_frame_output(id, frame)
    }

    /// Signal an incoming PCR event.
    pub fn signal_pcr(&self, pcr: VlcTick) -> VlcResult<PcrSignalStatus> {
        Ok(self.lock_inner()?.signal_pcr_locked(pcr))
    }
}

/// Allocate and initialize a new `VlcPcrSync` (`vlc_pcr_sync_New`).
pub fn vlc_pcr_sync_New() -> VlcPcrSync {
    VlcPcrSync::new()
}

/// Drop a `VlcPcrSync` instance (`vlc_pcr_sync_Delete`).
pub fn vlc_pcr_sync_Delete(_pcr_sync: VlcPcrSync) {}

/// Create a new ES ID (`vlc_pcr_sync_NewESID`).
pub fn vlc_pcr_sync_NewESID(pcr_sync: &VlcPcrSync) -> VlcResult<u32> {
    pcr_sync.new_es_id()
}

/// Delete an ES ID (`vlc_pcr_sync_DelESID`).
pub fn vlc_pcr_sync_DelESID(pcr_sync: &VlcPcrSync, id: u32) -> VlcResult<()> {
    pcr_sync.del_es_id(id)
}

/// Signal a frame input (`vlc_pcr_sync_SignalFrame`).
pub fn vlc_pcr_sync_SignalFrame(
    pcr_sync: &VlcPcrSync,
    id: u32,
    frame: &VlcFrame,
) -> VlcResult<()> {
    pcr_sync.signal_frame(id, frame)
}

/// Signal a frame output (`vlc_pcr_sync_SignalFrameOutput`).
pub fn vlc_pcr_sync_SignalFrameOutput(
    pcr_sync: &VlcPcrSync,
    id: u32,
    frame: &VlcFrame,
) -> VlcResult<VlcTick> {
    pcr_sync.signal_frame_output(id, frame)
}

/// Signal a PCR event (`vlc_pcr_sync_SignalPCR`).
pub fn vlc_pcr_sync_SignalPCR(pcr_sync: &VlcPcrSync, pcr: VlcTick) -> VlcResult<PcrSignalStatus> {
    pcr_sync.signal_pcr(pcr)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_with_dts(dts: VlcTick) -> VlcFrame {
        let mut frame = VlcFrame::new(Vec::new());
        frame.dts = dts;
        frame
    }

    #[test]
    fn fast_forward_pcr_when_empty_or_caught_up() {
        let sync = vlc_pcr_sync_New();
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, 500).unwrap(),
            PcrSignalStatus::ForwardPcr
        );

        let es = vlc_pcr_sync_NewESID(&sync).unwrap();
        vlc_pcr_sync_SignalFrame(&sync, es, &frame_with_dts(1_000)).unwrap();
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, 1_100).unwrap(),
            PcrSignalStatus::Queued
        );

        assert_eq!(
            vlc_pcr_sync_SignalFrameOutput(&sync, es, &frame_with_dts(1_000)).unwrap(),
            1_100
        );
        assert_eq!(
            vlc_pcr_sync_SignalPCR(&sync, 1_200).unwrap(),
            PcrSignalStatus::ForwardPcr
        );
    }

    #[test]
    fn single_es_queues_and_releases_pcr_on_matching_output() {
        let sync = VlcPcrSync::new();
        let es = sync.new_es_id().unwrap();

        sync.signal_frame(es, &frame_with_dts(2_000)).unwrap();
        assert_eq!(sync.signal_pcr(2_500).unwrap(), PcrSignalStatus::Queued);

        // Output earlier than recorded input DTS must not release the PCR.
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(1_900)).unwrap(),
            VLC_TICK_INVALID
        );
        // Output at or past recorded input DTS releases the PCR.
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(2_000)).unwrap(),
            2_500
        );
        // Queue is now empty.
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(2_100)).unwrap(),
            VLC_TICK_INVALID
        );
    }

    #[test]
    fn multi_es_waits_for_all_streams_and_handles_no_frame_before() {
        let sync = VlcPcrSync::new();
        let es0 = sync.new_es_id().unwrap();
        let es1 = sync.new_es_id().unwrap();

        sync.signal_frame(es0, &frame_with_dts(100)).unwrap();
        sync.signal_frame(es1, &frame_with_dts(200)).unwrap();

        assert_eq!(sync.signal_pcr(500).unwrap(), PcrSignalStatus::Queued);
        // Second PCR arrives with no new input frames -> no_frame_before = true.
        assert_eq!(sync.signal_pcr(600).unwrap(), PcrSignalStatus::Queued);

        // ES0 finishes first -> PCR 500 still waiting on ES1.
        assert_eq!(
            sync.signal_frame_output(es0, &frame_with_dts(100)).unwrap(),
            VLC_TICK_INVALID
        );
        // ES1 finishes -> PCR 500 is released.
        assert_eq!(
            sync.signal_frame_output(es1, &frame_with_dts(200)).unwrap(),
            500
        );
        // Next frame output immediately releases the no_frame_before PCR 600.
        assert_eq!(
            sync.signal_frame_output(es0, &frame_with_dts(110)).unwrap(),
            600
        );
    }

    #[test]
    fn discontinuity_blocks_pre_discontinuity_frames_then_resumes() {
        let sync = VlcPcrSync::new();
        let es = sync.new_es_id().unwrap();

        sync.signal_frame(es, &frame_with_dts(5_000)).unwrap();
        let mut disc = frame_with_dts(100);
        disc.flags = VLC_FRAME_FLAG_DISCONTINUITY;
        sync.signal_frame(es, &disc).unwrap();

        assert_eq!(sync.signal_pcr(150).unwrap(), PcrSignalStatus::Queued);

        // Pre-discontinuity output frame (DTS > discontinuity) must not release PCR 150.
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(4_000)).unwrap(),
            VLC_TICK_INVALID
        );
        // Post-discontinuity frame satisfies the event and releases PCR 150.
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(100)).unwrap(),
            150
        );

        // Discontinuity state was consumed on PCR 150, so later frames advance normally.
        sync.signal_frame(es, &frame_with_dts(200)).unwrap();
        assert_eq!(sync.signal_pcr(250).unwrap(), PcrSignalStatus::Queued);
        assert_eq!(
            sync.signal_frame_output(es, &frame_with_dts(200)).unwrap(),
            250
        );
    }

    #[test]
    fn es_id_reuse_and_invalid_inputs() {
        let sync = VlcPcrSync::new();
        let id0 = sync.new_es_id().unwrap();
        let id1 = sync.new_es_id().unwrap();
        assert_eq!((id0, id1), (0, 1));

        sync.del_es_id(id0).unwrap();
        assert!(matches!(
            sync.signal_frame(id0, &frame_with_dts(10)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            sync.signal_frame_output(id0, &frame_with_dts(10)),
            Err(VlcError::InvalidArg(_))
        ));

        let reused = sync.new_es_id().unwrap();
        assert_eq!(reused, 0);

        let mut bad_disc = frame_with_dts(VLC_TICK_INVALID);
        bad_disc.flags = VLC_FRAME_FLAG_DISCONTINUITY;
        assert!(matches!(
            sync.signal_frame(id1, &bad_disc),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(sync.del_es_id(99), Err(VlcError::InvalidArg(_))));
    }
}
