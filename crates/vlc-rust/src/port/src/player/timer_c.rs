//! Pure-Rust port of `videolan/vlc` `src/player/timer.c`.
//!
//! Upstream source: `src/player/timer.c` (and timer definitions from
//! `src/player/player.h` and `include/vlc_player.h`).
//!
//! Copyright © 2018 VLC authors and VideoLAN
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

use std::sync::Mutex;

use crate::prelude::*;

/// Maximum valid `VlcTick` value (`VLC_TICK_MAX` / `INT64_MAX`).
///
/// When used as `VlcPlayerTimerPoint::system_date`, indicates that the clock
/// was paused when the point was updated and no interpolation should occur.
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Minimum valid `VlcTick` value (`VLC_TICK_MIN` / `INT64_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Number of timer source slots maintained by `VlcPlayerTimer`
/// (`VLC_PLAYER_TIMER_TYPE_COUNT`).
pub const VLC_PLAYER_TIMER_TYPE_COUNT: usize = 2;

/// Timer source slot index (`enum vlc_player_timer_source_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum VlcPlayerTimerSourceType {
    /// Best available clock source (master ES > first ES > input).
    Best = 0,
    /// Video-only SMPTE timecode source.
    Smpte = 1,
}

/// Timer state event (`enum vlc_player_timer_event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcPlayerTimerEvent {
    /// Playback resumed / started playing.
    Playing,
    /// Playback paused at a given system date.
    Paused,
    /// Clock/stream discontinuity (e.g. end of a seek).
    Discontinuity,
    /// Player is stopping.
    Stopping,
}

/// Internal timer pause/resume tracking state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VlcPlayerTimerUpdateState {
    #[default]
    Resumed,
    Paused,
    Resuming,
}

/// Elementary stream identifier used as a timer source key (`vlc_es_id_t *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcEsId {
    /// Unique stream identifier.
    pub id: u64,
    /// Elementary stream category (`VIDEO_ES`, `AUDIO_ES`, `SPU_ES`, etc.).
    pub category: EsCategory,
}

impl VlcEsId {
    /// Creates a new `VlcEsId` with the given numeric ID and stream category.
    pub const fn new(id: u64, category: EsCategory) -> Self {
        Self { id, category }
    }

    /// Returns the ES category (`vlc_es_id_GetCat`).
    pub const fn category(&self) -> EsCategory {
        self.category
    }
}

/// Opaque handle identifying a registered player timer listener (`vlc_player_timer_id *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcPlayerTimerId(pub u64);

/// Player timer point (`struct vlc_player_timer_point`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcPlayerTimerPoint {
    /// Position in the range `[0.0, 1.0]`.
    pub position: f64,
    /// Playback rate of the player.
    pub rate: f64,
    /// Timestamp `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    /// Subtract `VLC_TICK_0` to obtain the zero-based media timestamp.
    pub ts: VlcTick,
    /// Media length `>= VLC_TICK_0` or `VLC_TICK_INVALID`.
    pub length: VlcTick,
    /// If `true`, `length` represents the live seek range and `position` is within it.
    pub live: bool,
    /// System date of this point, `VLC_TICK_INVALID` when unset, or `VLC_TICK_MAX` when paused.
    pub system_date: VlcTick,
}

impl Default for VlcPlayerTimerPoint {
    fn default() -> Self {
        Self {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            live: false,
            system_date: VLC_TICK_INVALID,
        }
    }
}

impl VlcPlayerTimerPoint {
    /// Interpolates this timer point to `system_now`
    /// (`vlc_player_timer_point_Interpolate`).
    pub fn interpolate(
        &self,
        system_now: VlcTick,
        out_ts: Option<&mut VlcTick>,
        out_pos: Option<&mut f64>,
    ) -> VlcResult<()> {
        vlc_player_timer_point_interpolate(self, system_now, out_ts, out_pos)
    }

    /// Computes the absolute system date of the next `next_interval` boundary
    /// (`vlc_player_timer_point_GetNextIntervalDate`).
    pub fn get_next_interval_date(
        &self,
        system_now: VlcTick,
        interpolated_ts: VlcTick,
        next_interval: VlcTick,
    ) -> VlcTick {
        vlc_player_timer_point_get_next_interval_date(
            self,
            system_now,
            interpolated_ts,
            next_interval,
        )
    }
}

/// SMPTE video frame timecode (`struct vlc_player_timer_smpte_timecode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcPlayerTimerSmpteTimecode {
    /// Hours `[0; n]`.
    pub hours: u32,
    /// Minutes `[0; 59]`.
    pub minutes: u32,
    /// Seconds `[0; 59]`.
    pub seconds: u32,
    /// Frame number `[0; n]`.
    pub frames: u32,
    /// Maximum number of digits needed to display `frames`.
    pub frame_resolution: u32,
    /// `true` if the source uses NTSC 29.97fps or 59.94fps drop-frame timecode.
    pub drop_frame: bool,
}

/// Callbacks for standard player timer updates (`struct vlc_player_timer_cbs`).
pub trait VlcPlayerTimerCbs: Send {
    /// Called when the state or time changes (mandatory).
    fn on_update(&mut self, value: &VlcPlayerTimerPoint);

    /// Called when the player timer is paused or stopping (optional).
    fn on_paused(&mut self, _system_date: VlcTick) {}

    /// Called when the player starts seeking (`Some(point)`) or finishes seeking (`None`) (optional).
    fn on_seek(&mut self, _value: Option<&VlcPlayerTimerPoint>) {}
}

/// Callbacks for SMPTE video frame timer updates (`struct vlc_player_timer_smpte_cbs`).
pub trait VlcPlayerTimerSmpteCbs: Send {
    /// Called when a new frame timecode is displayed (mandatory).
    fn on_update(&mut self, tc: &VlcPlayerTimerSmpteTimecode);

    /// Called when the player timer is paused or stopping (optional).
    fn on_paused(&mut self, _system_date: VlcTick) {}

    /// Called when the player starts seeking (`Some(point)`) or finishes seeking (`None`) (optional).
    fn on_seek(&mut self, _value: Option<&VlcPlayerTimerPoint>) {}
}

/// SMPTE frame-rate and drop-frame conversion state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcPlayerTimerSmpteState {
    pub last_framenum: u64,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub frame_resolution: u32,
    pub df_fps: u32,
    pub df: i32,
    pub frames_per_10mins: i32,
}

impl Default for VlcPlayerTimerSmpteState {
    fn default() -> Self {
        Self {
            last_framenum: u64::MAX,
            frame_rate: 0,
            frame_rate_base: 0,
            frame_resolution: 0,
            df_fps: 0,
            df: 0,
            frames_per_10mins: 0,
        }
    }
}

enum TimerCallbacks {
    Standard(Box<dyn VlcPlayerTimerCbs>),
    Smpte(Box<dyn VlcPlayerTimerSmpteCbs>),
}

struct TimerListenerEntry {
    id: VlcPlayerTimerId,
    period: VlcTick,
    last_update_date: VlcTick,
    cbs: TimerCallbacks,
}

struct TimerSource {
    listeners: Vec<TimerListenerEntry>,
    es: Option<VlcEsId>,
    point: VlcPlayerTimerPoint,
    seeking: bool,
    reported_pause_date: VlcTick,
    smpte: VlcPlayerTimerSmpteState,
}

impl Default for TimerSource {
    fn default() -> Self {
        Self {
            listeners: Vec::new(),
            es: None,
            point: VlcPlayerTimerPoint::default(),
            seeking: false,
            reported_pause_date: VLC_TICK_INVALID,
            smpte: VlcPlayerTimerSmpteState::default(),
        }
    }
}

impl TimerSource {
    fn send_seek(&mut self, point: Option<&VlcPlayerTimerPoint>, is_smpte: bool) {
        for timer in &mut self.listeners {
            match (&mut timer.cbs, is_smpte) {
                (TimerCallbacks::Smpte(cbs), true) => cbs.on_seek(point),
                (TimerCallbacks::Standard(cbs), false) => cbs.on_seek(point),
                _ => {}
            }
        }
    }

    fn send_pause(&mut self, system_date: VlcTick, is_smpte: bool) {
        for timer in &mut self.listeners {
            match (&mut timer.cbs, is_smpte) {
                (TimerCallbacks::Smpte(cbs), true) => cbs.on_paused(system_date),
                (TimerCallbacks::Standard(cbs), false) => {
                    timer.last_update_date = VLC_TICK_INVALID;
                    cbs.on_paused(system_date);
                }
                _ => {}
            }
        }
    }

    fn send_updates(&mut self, force_update: bool) {
        let point = self.point;
        for timer in &mut self.listeners {
            let TimerCallbacks::Standard(cbs) = &mut timer.cbs else {
                continue;
            };
            // Respect refresh delay of the timer
            let due = force_update
                || timer.period == VLC_TICK_INVALID
                || timer.last_update_date == VLC_TICK_INVALID
                || point.system_date == VLC_TICK_MAX // always update when paused
                || point.system_date.saturating_sub(timer.last_update_date) >= timer.period;

            if due {
                cbs.on_update(&point);
                timer.last_update_date = if point.system_date == VLC_TICK_MAX {
                    VLC_TICK_INVALID
                } else {
                    point.system_date
                };
            }
        }
    }

    fn update_smpte_fps(&mut self, frame_rate: u32, frame_rate_base: u32) {
        self.smpte.frame_rate = frame_rate;
        self.smpte.frame_rate_base = frame_rate_base;

        // Calculate everything that will be needed to create smpte timecodes
        self.smpte.frame_resolution = 0;

        let mut max_frames = frame_rate / frame_rate_base;
        let scaled_fps = (100u64 * frame_rate as u64) / frame_rate_base as u64;

        if max_frames == 29 && scaled_fps == 2997 {
            // SMPTE Timecode: 29.97 fps DF
            self.smpte.df = 2;
            self.smpte.df_fps = 30;
            self.smpte.frames_per_10mins = 17982; // 29.97 * 60 * 10
        } else if max_frames == 59 && scaled_fps == 5994 {
            // SMPTE Timecode: 59.94 fps DF
            self.smpte.df = 4;
            self.smpte.df_fps = 60;
            self.smpte.frames_per_10mins = 35964; // 59.94 * 60 * 10
        } else {
            self.smpte.df = 0;
        }

        while max_frames != 0 {
            max_frames /= 10;
            self.smpte.frame_resolution += 1;
        }
    }

    fn send_smpte_updates(&mut self) {
        let point = self.point;
        let mut tc = VlcPlayerTimerSmpteTimecode::default();
        let framenum: u64;
        let frame_rate: u32;
        let frame_rate_base: u32;

        if self.smpte.df > 0 {
            // Use the exact SMPTE framerate that can be different from the input
            // source (at demuxer/decoder level)
            assert!(self.smpte.df_fps == 30 || self.smpte.df_fps == 60);
            let df_num = self.smpte.df_fps * 1000;
            let df_den = 1001u32;

            // Convert the ts to a frame number
            let raw_frame = ((point.ts as f64) * (df_num as f64)
                / (df_den as f64)
                / (vlc_tick_from_sec(1) as f64))
                .round() as i64;

            // Drop 2 or 4 frames every minutes except every 10 minutes in order to
            // make one hour of timecode match one hour on the clock.
            let frames_per_10mins = self.smpte.frames_per_10mins as i64;
            let df = self.smpte.df as i64;
            let quot = raw_frame / frames_per_10mins;
            let rem = raw_frame % frames_per_10mins;

            let adjusted = raw_frame
                + (9 * df * quot)
                + (df * ((rem - df) / (frames_per_10mins / 10)));
            framenum = adjusted.max(0) as u64;

            tc.drop_frame = true;

            // Use 30 or 60 framerates for the next frames/seconds/minutes/hours
            // calculation
            frame_rate = self.smpte.df_fps;
            frame_rate_base = 1;
        } else {
            frame_rate = self.smpte.frame_rate;
            frame_rate_base = self.smpte.frame_rate_base;

            // Convert the ts to a frame number
            let raw_frame = ((point.ts as f64) * (frame_rate as f64)
                / (frame_rate_base as f64)
                / (vlc_tick_from_sec(1) as f64))
                .round() as i64;
            framenum = raw_frame.max(0) as u64;

            tc.drop_frame = false;
        }

        if framenum == self.smpte.last_framenum {
            return;
        }

        self.smpte.last_framenum = framenum;

        let fps_int = (frame_rate / frame_rate_base).max(1) as u64;
        let total_seconds = framenum * frame_rate_base as u64 / frame_rate as u64;
        tc.frames = (framenum % fps_int) as u32;
        tc.seconds = (total_seconds % 60) as u32;
        tc.minutes = ((total_seconds / 60) % 60) as u32;
        tc.hours = (total_seconds / 3600) as u32;
        tc.frame_resolution = self.smpte.frame_resolution;

        for timer in &mut self.listeners {
            if let TimerCallbacks::Smpte(cbs) = &mut timer.cbs {
                cbs.on_update(&tc);
            }
        }
    }
}

struct VlcPlayerTimerState {
    input_live: bool,
    input_length: VlcTick,
    input_normal_time: VlcTick,
    last_ts: VlcTick,
    start_offset: VlcTick,
    input_position: f64,

    seek_ts: VlcTick,
    seek_position: f64,
    update_state: VlcPlayerTimerUpdateState,
    pause_date: VlcTick,
    last_resume_date: VlcTick,
    stopping: bool,

    sources: [TimerSource; VLC_PLAYER_TIMER_TYPE_COUNT],
    next_id: u64,
}

impl Default for VlcPlayerTimerState {
    fn default() -> Self {
        let mut state = Self {
            input_live: false,
            input_length: VLC_TICK_INVALID,
            input_normal_time: VLC_TICK_0,
            last_ts: VLC_TICK_INVALID,
            start_offset: 0,
            input_position: 0.0,
            seek_ts: VLC_TICK_INVALID,
            seek_position: -1.0,
            update_state: VlcPlayerTimerUpdateState::Resumed,
            pause_date: VLC_TICK_INVALID,
            last_resume_date: VLC_TICK_INVALID,
            stopping: false,
            sources: [TimerSource::default(), TimerSource::default()],
            next_id: 1,
        };
        state.reset();
        state
    }
}

impl VlcPlayerTimerState {
    const BEST: usize = VlcPlayerTimerSourceType::Best as usize;
    const SMPTE: usize = VlcPlayerTimerSourceType::Smpte as usize;

    fn reset(&mut self) {
        self.input_live = false;
        self.input_length = VLC_TICK_INVALID;
        self.input_normal_time = VLC_TICK_0;
        self.last_ts = VLC_TICK_INVALID;
        self.start_offset = 0;
        self.input_position = 0.0;
        self.sources[Self::SMPTE].smpte.last_framenum = u64::MAX;
        self.seek_ts = VLC_TICK_INVALID;
        self.seek_position = -1.0;
        self.update_state = VlcPlayerTimerUpdateState::Resumed;
        self.pause_date = VLC_TICK_INVALID;
        self.last_resume_date = VLC_TICK_INVALID;
        self.stopping = false;
    }

    fn update_source_point(
        &mut self,
        source_idx: usize,
        rate: f64,
        ts: VlcTick,
        system_date: VlcTick,
    ) {
        assert!(ts >= VLC_TICK_0);
        assert!(self.input_normal_time >= VLC_TICK_0);

        let input_normal_time = self.input_normal_time;
        let start_offset = self.start_offset;
        let input_length = self.input_length;
        let input_live = self.input_live;
        let input_position = self.input_position;

        let source = &mut self.sources[source_idx];
        source.point.rate = rate;
        source.point.ts = ts - input_normal_time - start_offset + VLC_TICK_0;
        source.point.length = input_length;
        source.point.live = input_live;

        // Put an invalid date for the first point in order to disable
        // interpolation (behave as paused), indeed, we should wait for one more
        // point before starting interpolation (ideally, it should be more)
        if source.point.system_date == VLC_TICK_INVALID {
            source.point.system_date = VLC_TICK_MAX;
        } else {
            source.point.system_date = system_date;
        }

        if source.point.length != VLC_TICK_INVALID && !source.point.live {
            source.point.position =
                (ts - input_normal_time - start_offset) as f64 / source.point.length as f64;
        } else {
            source.point.position = input_position;
        }
    }

    fn update_best_source(
        &mut self,
        es_source: Option<VlcEsId>,
        es_source_is_master: bool,
        point: &VlcPlayerTimerPoint,
        system_date: VlcTick,
        mut force_update: bool,
    ) {
        // Best source priority:
        // 1/ es_source != NULL + master (from the master ES track)
        // 2/ es_source != NULL (from the first ES track updated)
        // 3/ es_source == NULL (from the input)
        if self.sources[Self::BEST].es.is_none() || es_source_is_master {
            self.sources[Self::BEST].es = es_source;
        }

        // Notify the best source
        if self.sources[Self::BEST].es == es_source || force_update {
            if self.sources[Self::BEST].point.rate != point.rate {
                self.last_ts = VLC_TICK_INVALID;
                force_update = true;
            }

            // When paused (VLC_TICK_MAX), the same ts can be sent more than one
            // time from the video source, only send it if different in that case.
            let prev_sys_date = self.sources[Self::BEST].point.system_date;
            if point.ts != self.last_ts
                || (prev_sys_date != system_date && system_date != VLC_TICK_MAX)
            {
                self.update_source_point(Self::BEST, point.rate, point.ts, system_date);
                self.last_ts = point.ts;

                // It is possible to receive valid points while seeking. These
                // points could be updated when the input thread didn't yet process
                // the seek request.
                if !self.sources[Self::BEST].seeking {
                    // Reset seek time/position now that we receive a valid point
                    // and seek was processed
                    self.seek_ts = VLC_TICK_INVALID;
                    self.seek_position = -1.0;
                }

                if !self.sources[Self::BEST].listeners.is_empty() {
                    self.sources[Self::BEST].send_updates(force_update);
                }

                if self.update_state == VlcPlayerTimerUpdateState::Resuming {
                    self.update_state = VlcPlayerTimerUpdateState::Resumed;
                    self.pause_date = VLC_TICK_INVALID;
                }
            }
        }
    }

    fn update_smpte_source(
        &mut self,
        es_source: Option<VlcEsId>,
        point: &VlcPlayerTimerPoint,
        system_date: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
    ) {
        // SMPTE source: only the video source
        if self.sources[Self::SMPTE].es.is_none()
            && es_source.is_some_and(|es| es.category() == EsCategory::Video)
        {
            self.sources[Self::SMPTE].es = es_source;
        }

        // Notify the SMPTE source, also notify when the video output was rendered
        // while the clock was paused
        if self.sources[Self::SMPTE].es == es_source && self.sources[Self::SMPTE].es.is_some() {
            if frame_rate != 0
                && (frame_rate != self.sources[Self::SMPTE].smpte.frame_rate
                    || frame_rate_base != self.sources[Self::SMPTE].smpte.frame_rate_base)
            {
                assert!(frame_rate_base != 0);
                self.sources[Self::SMPTE].update_smpte_fps(frame_rate, frame_rate_base);
            }

            if self.sources[Self::SMPTE].smpte.frame_rate != 0 {
                self.update_source_point(Self::SMPTE, point.rate, point.ts, system_date);

                if !self.sources[Self::SMPTE].listeners.is_empty() {
                    self.sources[Self::SMPTE].send_smpte_updates();
                }
            }
        }
    }
}

/// Thread-safe player timer state (`struct vlc_player_timer`).
pub struct VlcPlayerTimer {
    inner: Mutex<VlcPlayerTimerState>,
}

impl Default for VlcPlayerTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlayerTimer {
    /// Creates and initializes a new `VlcPlayerTimer` (`vlc_player_InitTimer`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VlcPlayerTimerState::default()),
        }
    }

    /// Resets the timer state while preserving registered listeners (`vlc_player_ResetTimer`).
    pub fn reset(&self) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        state.reset();
    }

    /// Re-initializes sources and resets timer state (`vlc_player_InitTimer`).
    pub fn init(&self) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for source in &mut state.sources {
            source.listeners.clear();
            source.point.system_date = VLC_TICK_INVALID;
            source.es = None;
            source.seeking = false;
            source.reported_pause_date = VLC_TICK_INVALID;
            source.smpte = VlcPlayerTimerSmpteState::default();
        }
        state.reset();
    }

    /// Verifies that no timer listeners remain registered (`vlc_player_DestroyTimer`).
    pub fn destroy(&self) {
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for source in &state.sources {
            assert!(source.listeners.is_empty());
        }
    }

    /// Handles a timer lifecycle/state event (`vlc_player_UpdateTimerEvent`).
    pub fn update_event(
        &self,
        es_source: Option<VlcEsId>,
        event: VlcPlayerTimerEvent,
        system_date: VlcTick,
    ) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        match event {
            VlcPlayerTimerEvent::Discontinuity => {
                assert_eq!(system_date, VLC_TICK_INVALID);
                for i in 0..VLC_PLAYER_TIMER_TYPE_COUNT {
                    let source = &mut state.sources[i];
                    if source.es != es_source {
                        continue;
                    }

                    // There can be several discontinuities on the same source
                    // for one seek request, hence the need of the
                    // 'seeking' variable to notify only once the end of
                    // the seek request.
                    if source.seeking {
                        source.seeking = false;
                        source.send_seek(None, i == VlcPlayerTimerState::SMPTE);
                    }
                    source.point.system_date = VLC_TICK_INVALID;
                }
            }

            VlcPlayerTimerEvent::Paused => {
                assert_ne!(system_date, VLC_TICK_INVALID);

                // An ES PAUSED event can be delivered after its pause was
                // resumed. It is still reported: per-ES events are delivered
                // in order, but it should not touch player timer state.
                if es_source.is_none()
                    || state.last_resume_date == VLC_TICK_INVALID
                    || system_date >= state.last_resume_date
                {
                    state.update_state = VlcPlayerTimerUpdateState::Paused;
                    state.pause_date = system_date;
                }

                for i in 0..VLC_PLAYER_TIMER_TYPE_COUNT {
                    let source = &mut state.sources[i];
                    if source.es != es_source {
                        continue;
                    }

                    // The input and the output signal the same pause with the
                    // same date
                    if source.reported_pause_date == system_date {
                        continue;
                    }
                    source.reported_pause_date = system_date;
                    source.send_pause(system_date, i == VlcPlayerTimerState::SMPTE);
                }
            }

            VlcPlayerTimerEvent::Playing => {
                assert!(!state.stopping);
                if system_date != VLC_TICK_INVALID {
                    state.last_resume_date = system_date;
                }
                state.update_state = VlcPlayerTimerUpdateState::Resuming;
            }

            VlcPlayerTimerEvent::Stopping => {
                state.stopping = true;
                for i in 0..VLC_PLAYER_TIMER_TYPE_COUNT {
                    state.sources[i].send_pause(system_date, i == VlcPlayerTimerState::SMPTE);
                }
            }
        }
    }

    /// Updates seek target state and notifies listeners (`vlc_player_UpdateTimerSeekState`).
    pub fn update_seek_state(&self, time: VlcTick, position: f64) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let best_point = state.sources[VlcPlayerTimerState::BEST].point;

        if time == VLC_TICK_INVALID {
            assert!(position >= 0.0);
            if best_point.length != VLC_TICK_INVALID {
                state.seek_ts = (position * best_point.length as f64) as VlcTick;
            } else {
                state.seek_ts = VLC_TICK_INVALID;
            }
        } else {
            state.seek_ts = time;
        }

        if position < 0.0 {
            assert_ne!(time, VLC_TICK_INVALID);
            if best_point.length != VLC_TICK_INVALID && !best_point.live {
                state.seek_position = time as f64 / best_point.length as f64;
            }
        } else {
            state.seek_position = position;
        }

        let point = VlcPlayerTimerPoint {
            position: state.seek_position,
            rate: best_point.rate,
            ts: state.seek_ts,
            length: best_point.length,
            live: best_point.live,
            system_date: VLC_TICK_MAX,
        };

        state.sources[VlcPlayerTimerState::BEST].seeking = true;
        state.sources[VlcPlayerTimerState::BEST].send_seek(Some(&point), false);

        state.sources[VlcPlayerTimerState::SMPTE].seeking = true;
        state.sources[VlcPlayerTimerState::SMPTE].send_seek(Some(&point), true);
    }

    /// Updates the player timer from an input or ES clock source (`vlc_player_UpdateTimer`).
    pub fn update(
        &self,
        es_source: Option<VlcEsId>,
        es_source_is_master: bool,
        point: &VlcPlayerTimerPoint,
        normal_time: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        start_offset: VlcTick,
    ) {
        // A null source can't be the master
        assert!(es_source.is_some() || !es_source_is_master);

        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut force_update = false;

        if es_source.is_none() {
            // Only valid for input sources
            if normal_time != VLC_TICK_INVALID && state.input_normal_time != normal_time {
                state.input_normal_time = normal_time;
                state.last_ts = VLC_TICK_INVALID;
                force_update = true;
            }
            if state.input_length != point.length && point.length >= VLC_TICK_0 {
                state.input_length = point.length;
                state.last_ts = VLC_TICK_INVALID;
                force_update = true;
            }
            if state.input_live != point.live {
                state.input_live = point.live;
                force_update = true;
            }
            if start_offset > 0 {
                state.start_offset = start_offset;
            }
            // Will likely be overridden by non input source
            state.input_position = point.position;

            if point.ts == VLC_TICK_INVALID || point.system_date == VLC_TICK_INVALID {
                // ts can only be invalid from the input source
                return;
            }
        }

        assert_ne!(point.ts, VLC_TICK_INVALID);

        let mut system_date = point.system_date;
        if state.update_state == VlcPlayerTimerUpdateState::Paused {
            if es_source.is_some() && point.system_date == VLC_TICK_MAX {
                // Update was forced, probably a next/prev frame
                force_update = true;
            }
            system_date = VLC_TICK_MAX;
        }

        if !state.stopping {
            state.update_best_source(
                es_source,
                es_source_is_master,
                point,
                system_date,
                force_update,
            );
        }

        state.update_smpte_source(es_source, point, system_date, frame_rate, frame_rate_base);
    }

    /// Removes an ES source from the timer (`vlc_player_RemoveTimerSource`).
    pub fn remove_source(&self, es_source: Option<VlcEsId>) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        // Unlikely case where the source ES is deleted while seeking
        if state.sources[VlcPlayerTimerState::BEST].es == es_source
            && state.sources[VlcPlayerTimerState::BEST].seeking
        {
            state.sources[VlcPlayerTimerState::BEST].seeking = false;
            state.sources[VlcPlayerTimerState::BEST].send_seek(None, false);
        }
        if state.sources[VlcPlayerTimerState::SMPTE].es == es_source
            && state.sources[VlcPlayerTimerState::SMPTE].seeking
        {
            state.sources[VlcPlayerTimerState::SMPTE].seeking = false;
            state.sources[VlcPlayerTimerState::SMPTE].send_seek(None, true);
        }

        for source in &mut state.sources {
            if source.es == es_source {
                // Discontinuity should have been already signaled
                assert_eq!(source.point.system_date, VLC_TICK_INVALID);
                source.es = None;
            }
        }
    }

    /// Queries the current or interpolated timer timestamp and position
    /// (`vlc_player_GetTimerPoint`).
    pub fn get_point(
        &self,
        seeking: &mut bool,
        mut system_now: VlcTick,
        out_ts: Option<&mut VlcTick>,
        out_pos: Option<&mut f64>,
    ) -> VlcResult<()> {
        let state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let timer_seeking = state.seek_ts != VLC_TICK_INVALID || state.seek_position >= 0.0;

        if *seeking && timer_seeking {
            if let Some(ts_slot) = out_ts {
                if state.seek_ts == VLC_TICK_INVALID {
                    return Err(VlcError::Generic(
                        "seek timestamp unavailable".to_string(),
                    ));
                }
                *ts_slot = state.seek_ts;
            }
            if let Some(pos_slot) = out_pos {
                if state.seek_position < 0.0 {
                    return Err(VlcError::Generic(
                        "seek position unavailable".to_string(),
                    ));
                }
                *pos_slot = state.seek_position;
            }
            return Ok(());
        }

        let best_point = &state.sources[VlcPlayerTimerState::BEST].point;
        if best_point.system_date == VLC_TICK_INVALID {
            return Err(VlcError::Generic(
                "timer best source has no valid point".to_string(),
            ));
        }

        if system_now != VLC_TICK_INVALID {
            // If paused, force interpolation to the paused date
            if state.pause_date != VLC_TICK_INVALID {
                system_now = state.pause_date;
            }
            vlc_player_timer_point_interpolate(best_point, system_now, out_ts, out_pos)?;
        } else {
            if let Some(ts_slot) = out_ts {
                *ts_slot = best_point.ts;
            }
            if let Some(pos_slot) = out_pos {
                *pos_slot = best_point.position;
            }
        }

        *seeking = timer_seeking;
        Ok(())
    }

    /// Registers a standard timer listener (`vlc_player_AddTimer`).
    pub fn add_timer(
        &self,
        min_period: VlcTick,
        cbs: Box<dyn VlcPlayerTimerCbs>,
    ) -> VlcPlayerTimerId {
        assert!(min_period >= VLC_TICK_0 || min_period == VLC_TICK_INVALID);

        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = VlcPlayerTimerId(state.next_id);
        state.next_id += 1;

        state.sources[VlcPlayerTimerState::BEST]
            .listeners
            .push(TimerListenerEntry {
                id,
                period: min_period,
                last_update_date: VLC_TICK_INVALID,
                cbs: TimerCallbacks::Standard(cbs),
            });

        id
    }

    /// Registers an SMPTE video frame timer listener (`vlc_player_AddSmpteTimer`).
    pub fn add_smpte_timer(&self, cbs: Box<dyn VlcPlayerTimerSmpteCbs>) -> VlcPlayerTimerId {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = VlcPlayerTimerId(state.next_id);
        state.next_id += 1;

        state.sources[VlcPlayerTimerState::SMPTE]
            .listeners
            .push(TimerListenerEntry {
                id,
                period: VLC_TICK_INVALID,
                last_update_date: VLC_TICK_INVALID,
                cbs: TimerCallbacks::Smpte(cbs),
            });

        id
    }

    /// Unregisters a previously added timer or SMPTE timer (`vlc_player_RemoveTimer`).
    pub fn remove_timer(&self, timer_id: VlcPlayerTimerId) -> bool {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        for source in &mut state.sources {
            if let Some(idx) = source.listeners.iter().position(|entry| entry.id == timer_id) {
                source.listeners.remove(idx);
                return true;
            }
        }
        false
    }
}

/// Initializes a player timer (`vlc_player_InitTimer`).
pub fn vlc_player_init_timer(timer: &VlcPlayerTimer) {
    timer.init();
}

/// Destroys a player timer, asserting no listeners remain (`vlc_player_DestroyTimer`).
pub fn vlc_player_destroy_timer(timer: &VlcPlayerTimer) {
    timer.destroy();
}

/// Resets a player timer (`vlc_player_ResetTimer`).
pub fn vlc_player_reset_timer(timer: &VlcPlayerTimer) {
    timer.reset();
}

/// Updates a player timer event (`vlc_player_UpdateTimerEvent`).
pub fn vlc_player_update_timer_event(
    timer: &VlcPlayerTimer,
    es_source: Option<VlcEsId>,
    event: VlcPlayerTimerEvent,
    system_date: VlcTick,
) {
    timer.update_event(es_source, event, system_date);
}

/// Updates the seek state on a player timer (`vlc_player_UpdateTimerSeekState`).
pub fn vlc_player_update_timer_seek_state(timer: &VlcPlayerTimer, time: VlcTick, position: f64) {
    timer.update_seek_state(time, position);
}

/// Updates a player timer from a clock/source point (`vlc_player_UpdateTimer`).
pub fn vlc_player_update_timer(
    timer: &VlcPlayerTimer,
    es_source: Option<VlcEsId>,
    es_source_is_master: bool,
    point: &VlcPlayerTimerPoint,
    normal_time: VlcTick,
    frame_rate: u32,
    frame_rate_base: u32,
    start_offset: VlcTick,
) {
    timer.update(
        es_source,
        es_source_is_master,
        point,
        normal_time,
        frame_rate,
        frame_rate_base,
        start_offset,
    );
}

/// Removes an ES source from a player timer (`vlc_player_RemoveTimerSource`).
pub fn vlc_player_remove_timer_source(timer: &VlcPlayerTimer, es_source: Option<VlcEsId>) {
    timer.remove_source(es_source);
}

/// Reads or interpolates the current timer point (`vlc_player_GetTimerPoint`).
pub fn vlc_player_get_timer_point(
    timer: &VlcPlayerTimer,
    seeking: &mut bool,
    system_now: VlcTick,
    out_ts: Option<&mut VlcTick>,
    out_pos: Option<&mut f64>,
) -> VlcResult<()> {
    timer.get_point(seeking, system_now, out_ts, out_pos)
}

/// Registers a standard timer listener (`vlc_player_AddTimer`).
pub fn vlc_player_add_timer(
    timer: &VlcPlayerTimer,
    min_period: VlcTick,
    cbs: Box<dyn VlcPlayerTimerCbs>,
) -> VlcPlayerTimerId {
    timer.add_timer(min_period, cbs)
}

/// Registers an SMPTE timer listener (`vlc_player_AddSmpteTimer`).
pub fn vlc_player_add_smpte_timer(
    timer: &VlcPlayerTimer,
    cbs: Box<dyn VlcPlayerTimerSmpteCbs>,
) -> VlcPlayerTimerId {
    timer.add_smpte_timer(cbs)
}

/// Unregisters a timer listener (`vlc_player_RemoveTimer`).
pub fn vlc_player_remove_timer(timer: &VlcPlayerTimer, timer_id: VlcPlayerTimerId) -> bool {
    timer.remove_timer(timer_id)
}

/// Interpolates the last timer value to `system_now` (`vlc_player_timer_point_Interpolate`).
pub fn vlc_player_timer_point_interpolate(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
    out_ts: Option<&mut VlcTick>,
    out_pos: Option<&mut f64>,
) -> VlcResult<()> {
    assert!(system_now > 0);
    assert!(out_ts.is_some() || out_pos.is_some());

    // A system_date == VLC_TICK_MAX means the clock was paused when it updated
    // this point, so there is nothing to interpolate
    let drift: VlcTick = if point.system_date == VLC_TICK_MAX {
        0
    } else {
        ((system_now - point.system_date) as f64 * point.rate) as VlcTick
    };
    let mut ts = point.ts;
    let mut pos = point.position;

    if ts != VLC_TICK_INVALID {
        ts += drift;
        if ts < VLC_TICK_0 {
            return Err(VlcError::Generic(
                "interpolated timestamp precedes VLC_TICK_0".to_string(),
            ));
        }
    }
    if point.length != VLC_TICK_INVALID && !point.live {
        pos += drift as f64 / point.length as f64;
        if pos < 0.0 {
            return Err(VlcError::Generic(
                "interpolated position is negative".to_string(),
            ));
        }
        if pos > 1.0 {
            pos = 1.0;
        }
        if ts > point.length {
            ts = point.length;
        }
    }

    if let Some(ts_slot) = out_ts {
        *ts_slot = ts;
    }
    if let Some(pos_slot) = out_pos {
        *pos_slot = pos;
    }

    Ok(())
}

/// Computes the absolute system date of the next interval boundary
/// (`vlc_player_timer_point_GetNextIntervalDate`).
pub fn vlc_player_timer_point_get_next_interval_date(
    point: &VlcPlayerTimerPoint,
    system_now: VlcTick,
    interpolated_ts: VlcTick,
    next_interval: VlcTick,
) -> VlcTick {
    assert!(system_now > 0);
    assert_ne!(next_interval, VLC_TICK_INVALID);

    let ts_interval = interpolated_ts / next_interval;
    let ts_next_interval = ts_interval * next_interval + next_interval;

    ((ts_next_interval - interpolated_ts) as f64 / point.rate + system_now as f64) as VlcTick
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default, Clone)]
    struct RecordedEvents {
        updates: Vec<VlcPlayerTimerPoint>,
        pauses: Vec<VlcTick>,
        seeks: Vec<Option<VlcPlayerTimerPoint>>,
        smpte_updates: Vec<VlcPlayerTimerSmpteTimecode>,
    }

    struct StandardRecorder(Arc<Mutex<RecordedEvents>>);

    impl VlcPlayerTimerCbs for StandardRecorder {
        fn on_update(&mut self, value: &VlcPlayerTimerPoint) {
            self.0.lock().unwrap().updates.push(*value);
        }

        fn on_paused(&mut self, system_date: VlcTick) {
            self.0.lock().unwrap().pauses.push(system_date);
        }

        fn on_seek(&mut self, value: Option<&VlcPlayerTimerPoint>) {
            self.0.lock().unwrap().seeks.push(value.copied());
        }
    }

    struct SmpteRecorder(Arc<Mutex<RecordedEvents>>);

    impl VlcPlayerTimerSmpteCbs for SmpteRecorder {
        fn on_update(&mut self, tc: &VlcPlayerTimerSmpteTimecode) {
            self.0.lock().unwrap().smpte_updates.push(*tc);
        }

        fn on_paused(&mut self, system_date: VlcTick) {
            self.0.lock().unwrap().pauses.push(system_date);
        }

        fn on_seek(&mut self, value: Option<&VlcPlayerTimerPoint>) {
            self.0.lock().unwrap().seeks.push(value.copied());
        }
    }

    #[test]
    fn test_init_reset_and_empty_get_point() {
        let timer = VlcPlayerTimer::new();
        let mut seeking = false;
        let mut ts = 0;
        let mut pos = 0.0;
        assert!(vlc_player_get_timer_point(
            &timer,
            &mut seeking,
            vlc_tick_from_sec(1),
            Some(&mut ts),
            Some(&mut pos),
        )
        .is_err());

        vlc_player_reset_timer(&timer);
        vlc_player_destroy_timer(&timer);
    }

    #[test]
    fn test_point_interpolate_and_next_interval_date() {
        let len = vlc_tick_from_sec(10);
        let point = VlcPlayerTimerPoint {
            position: 0.2,
            rate: 2.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(2),
            length: len,
            live: false,
            system_date: vlc_tick_from_sec(100),
        };

        // At 101s with rate 2.0, drift is +2s => ts = 4s + VLC_TICK_0, pos = 0.4
        let mut out_ts = 0;
        let mut out_pos = 0.0;
        vlc_player_timer_point_interpolate(
            &point,
            vlc_tick_from_sec(101),
            Some(&mut out_ts),
            Some(&mut out_pos),
        )
        .unwrap();
        assert_eq!(out_ts, VLC_TICK_0 + vlc_tick_from_sec(4));
        assert!((out_pos - 0.4).abs() < 1e-9);

        // Next 1s interval from ts = 4s + 1us at rate 2.0 arrives in ~0.5s minus 0.5us
        let next_date = vlc_player_timer_point_get_next_interval_date(
            &point,
            vlc_tick_from_sec(101),
            out_ts,
            vlc_tick_from_sec(1),
        );
        assert_eq!(next_date, vlc_tick_from_sec(101) + 499_999);

        // Clamps to length / 1.0 when overshooting end of media
        vlc_player_timer_point_interpolate(
            &point,
            vlc_tick_from_sec(120),
            Some(&mut out_ts),
            Some(&mut out_pos),
        )
        .unwrap();
        assert_eq!(out_ts, len);
        assert_eq!(out_pos, 1.0);

        // Paused point (system_date == VLC_TICK_MAX) returns uninterpolated values
        let paused_point = VlcPlayerTimerPoint {
            system_date: VLC_TICK_MAX,
            ..point
        };
        vlc_player_timer_point_interpolate(
            &paused_point,
            vlc_tick_from_sec(150),
            Some(&mut out_ts),
            Some(&mut out_pos),
        )
        .unwrap();
        assert_eq!(out_ts, point.ts);
        assert_eq!(out_pos, point.position);
    }

    #[test]
    fn test_best_source_updates_seek_and_pause_flow() {
        let timer = VlcPlayerTimer::new();
        let rec = Arc::new(Mutex::new(RecordedEvents::default()));
        let tid = vlc_player_add_timer(
            &timer,
            vlc_tick_from_ms(500),
            Box::new(StandardRecorder(Arc::clone(&rec))),
        );

        let audio_es = VlcEsId::new(1, EsCategory::Audio);
        let len = vlc_tick_from_sec(100);

        // Input source sets media length
        let input_pt = VlcPlayerTimerPoint {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_INVALID,
            length: len,
            live: false,
            system_date: VLC_TICK_INVALID,
        };
        vlc_player_update_timer(&timer, None, false, &input_pt, VLC_TICK_0, 0, 0, 0);

        // First ES point disables interpolation (system_date becomes VLC_TICK_MAX)
        let p1 = VlcPlayerTimerPoint {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_0 + vlc_tick_from_sec(10),
            length: len,
            live: false,
            system_date: vlc_tick_from_sec(1),
        };
        vlc_player_update_timer(&timer, Some(audio_es), true, &p1, VLC_TICK_INVALID, 0, 0, 0);

        // Second ES point provides real system_date
        let p2 = VlcPlayerTimerPoint {
            ts: VLC_TICK_0 + vlc_tick_from_sec(11),
            system_date: vlc_tick_from_sec(2),
            ..p1
        };
        vlc_player_update_timer(&timer, Some(audio_es), true, &p2, VLC_TICK_INVALID, 0, 0, 0);

        // Seek state -> Discontinuity ends seek
        vlc_player_update_timer_seek_state(&timer, vlc_tick_from_sec(50), -1.0);
        let mut seeking = true;
        let mut seek_ts = 0;
        let mut seek_pos = 0.0;
        vlc_player_get_timer_point(
            &timer,
            &mut seeking,
            vlc_tick_from_sec(3),
            Some(&mut seek_ts),
            Some(&mut seek_pos),
        )
        .unwrap();
        assert_eq!(seek_ts, vlc_tick_from_sec(50));
        assert!((seek_pos - 0.5).abs() < 1e-9);

        vlc_player_update_timer_event(
            &timer,
            Some(audio_es),
            VlcPlayerTimerEvent::Discontinuity,
            VLC_TICK_INVALID,
        );

        // Pause deduplication on same system_date
        let pause_at = vlc_tick_from_sec(4);
        vlc_player_update_timer_event(&timer, Some(audio_es), VlcPlayerTimerEvent::Paused, pause_at);
        vlc_player_update_timer_event(&timer, Some(audio_es), VlcPlayerTimerEvent::Paused, pause_at);

        {
            let guard = rec.lock().unwrap();
            assert_eq!(guard.updates.len(), 2);
            assert_eq!(guard.updates[0].system_date, VLC_TICK_MAX);
            assert_eq!(guard.updates[1].system_date, vlc_tick_from_sec(2));
            assert_eq!(guard.seeks.len(), 2);
            assert!(guard.seeks[0].is_some());
            assert!(guard.seeks[1].is_none());
            assert_eq!(guard.pauses, vec![pause_at]);
        }

        vlc_player_remove_timer_source(&timer, Some(audio_es));
        assert!(vlc_player_remove_timer(&timer, tid));
        vlc_player_destroy_timer(&timer);
    }

    #[test]
    fn test_smpte_drop_frame_and_non_drop_frame() {
        let timer = VlcPlayerTimer::new();
        let rec = Arc::new(Mutex::new(RecordedEvents::default()));
        let sid = vlc_player_add_smpte_timer(&timer, Box::new(SmpteRecorder(Arc::clone(&rec))));
        let video_es = VlcEsId::new(2, EsCategory::Video);

        // 29.97 fps drop-frame (30000 / 1001)
        let mut pt = VlcPlayerTimerPoint {
            position: 0.0,
            rate: 1.0,
            ts: VLC_TICK_0,
            length: VLC_TICK_INVALID,
            live: false,
            system_date: vlc_tick_from_sec(1),
        };
        // Frame 0 -> 00:00:00;00
        vlc_player_update_timer(&timer, Some(video_es), true, &pt, VLC_TICK_INVALID, 30000, 1001, 0);

        // Duplicate frame 0 should be deduplicated
        vlc_player_update_timer(&timer, Some(video_es), true, &pt, VLC_TICK_INVALID, 30000, 1001, 0);

        // Exact frame 1800 in 29.97fps (60.06s) drops ;00 and ;01 => 00:01:00;02
        pt.ts = VLC_TICK_0 + vlc_tick_from_ms(60_060);
        pt.system_date = vlc_tick_from_sec(61);
        vlc_player_update_timer(&timer, Some(video_es), true, &pt, VLC_TICK_INVALID, 30000, 1001, 0);

        // Exact 10-minute mark (frame 17982, 599.9994s) does NOT drop => 00:10:00;00
        pt.ts = VLC_TICK_0 + 599_999_400;
        pt.system_date = vlc_tick_from_sec(600);
        vlc_player_update_timer(&timer, Some(video_es), true, &pt, VLC_TICK_INVALID, 30000, 1001, 0);

        // Switch to 24 fps non-drop-frame at 1.5s => 00:00:01:12
        pt.ts = VLC_TICK_0 + vlc_tick_from_ms(1_500);
        pt.system_date = vlc_tick_from_sec(602);
        vlc_player_update_timer(&timer, Some(video_es), true, &pt, VLC_TICK_INVALID, 24, 1, 0);

        {
            let guard = rec.lock().unwrap();
            assert_eq!(guard.smpte_updates.len(), 4);
            assert_eq!(
                guard.smpte_updates[0],
                VlcPlayerTimerSmpteTimecode {
                    hours: 0,
                    minutes: 0,
                    seconds: 0,
                    frames: 0,
                    frame_resolution: 2,
                    drop_frame: true,
                }
            );
            assert_eq!(
                guard.smpte_updates[1],
                VlcPlayerTimerSmpteTimecode {
                    hours: 0,
                    minutes: 1,
                    seconds: 0,
                    frames: 2,
                    frame_resolution: 2,
                    drop_frame: true,
                }
            );
            assert_eq!(
                guard.smpte_updates[2],
                VlcPlayerTimerSmpteTimecode {
                    hours: 0,
                    minutes: 10,
                    seconds: 0,
                    frames: 0,
                    frame_resolution: 2,
                    drop_frame: true,
                }
            );
            assert_eq!(
                guard.smpte_updates[3],
                VlcPlayerTimerSmpteTimecode {
                    hours: 0,
                    minutes: 0,
                    seconds: 1,
                    frames: 12,
                    frame_resolution: 2,
                    drop_frame: false,
                }
            );
        }

        vlc_player_update_timer_event(
            &timer,
            Some(video_es),
            VlcPlayerTimerEvent::Discontinuity,
            VLC_TICK_INVALID,
        );
        vlc_player_remove_timer_source(&timer, Some(video_es));
        assert!(vlc_player_remove_timer(&timer, sid));
        vlc_player_destroy_timer(&timer);
    }
}
