//! Pure-Rust port of `videolan/vlc` `src/clock/input_clock.h`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `src/clock/input_clock.h` (and `src/clock/input_clock.c` semantics)
//! - Copyright (C) 2008-2018 VLC authors and VideoLAN
//! - Copyright (C) 2008 Laurent Aimar
//! - Copyright (C) 2023-2025 Alexandre Janniaux <ajanni@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Input clock synchronization: manages clock drift estimation, reception
//! jitter observation, pace/buffering control, rate/pause/origin adjustments,
//! and listener notifications.
//!
//! This API is reentrant but not thread-safe.

use std::fmt;

use crate::prelude::*;

/// Latency gap threshold used to detect unexpected stream clock discontinuities
/// (300 ms, matching `CR_MEAN_PTS_GAP` / `CR_MAX_GAP`).
pub const CR_MEAN_PTS_GAP: VlcTick = vlc_tick_from_ms(300);

/// Maximum allowed gap between stream progress and scaled system progress before
/// a stream discontinuity is declared.
pub const CR_MAX_GAP: VlcTick = CR_MEAN_PTS_GAP;

/// Rate (in 1/256 units) at which the input reads faster to build internal
/// extra buffering when pace control is available.
pub const CR_BUFFERING_RATE: VlcTick = 48;

/// Extra internal buffering target (`100 ms`).
pub const CR_BUFFERING_TARGET: VlcTick = vlc_tick_from_ms(100);

/// Number of recent late-arrival observations retained for median jitter estimation.
pub const INPUT_CLOCK_LATE_COUNT: usize = 3;

/// Minimum averaging window length for drift estimation (`i_cr_average`).
pub const INPUT_CLOCK_MIN_CR_AVERAGE: i32 = 10;

/// Interval between consecutive drift moving-average updates when pace cannot be controlled.
pub const INPUT_CLOCK_DRIFT_UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(200);

/// Listener callback interface corresponding to `struct vlc_input_clock_cbs`.
///
/// See [`InputClock::attach_listener`] / [`input_clock_AttachListener`].
pub trait VlcInputClockListener {
    /// Notify the listener that the buffering made progress.
    ///
    /// - `ck_system`: time reference for the buffering progress
    /// - `ck_stream`: progress of the buffering in ticks
    /// - `rate`: current playback rate for the buffering
    /// - `discontinuity`: PCR discontinuity with the previous update
    ///
    /// Returns how much time the playback has drifted from the main clock.
    fn update(
        &mut self,
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    ) -> VlcTick;

    /// Notify the listener that the buffering needed a reset.
    fn reset(&mut self) {}
}

/// Callback table struct mirroring C `struct vlc_input_clock_cbs`.
pub struct vlc_input_clock_cbs {
    pub update: Box<dyn FnMut(VlcTick, VlcTick, f64, bool) -> VlcTick>,
    pub reset: Option<Box<dyn FnMut()>>,
}

impl vlc_input_clock_cbs {
    /// Constructs a new `vlc_input_clock_cbs` callback table.
    pub fn new(
        update: impl FnMut(VlcTick, VlcTick, f64, bool) -> VlcTick + 'static,
        reset: Option<Box<dyn FnMut()>>,
    ) -> Self {
        Self {
            update: Box::new(update),
            reset,
        }
    }
}

impl fmt::Debug for vlc_input_clock_cbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("vlc_input_clock_cbs")
            .field("has_reset", &self.reset.is_some())
            .finish()
    }
}

impl VlcInputClockListener for vlc_input_clock_cbs {
    fn update(
        &mut self,
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    ) -> VlcTick {
        (self.update)(ck_system, ck_stream, rate, discontinuity)
    }

    fn reset(&mut self) {
        if let Some(ref mut reset_fn) = self.reset {
            reset_fn();
        }
    }
}

/// Snapshot of the current input clock reference and duration state,
/// returned by [`InputClock::get_state`] / [`input_clock_GetState`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputClockState {
    pub stream_start: VlcTick,
    pub system_start: VlcTick,
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

/// Snapshot of the buffered stream and system durations,
/// returned by [`InputClock::get_buffering_duration`] / [`input_clock_GetBufferingDuration`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputClockBufferingDuration {
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct ClockPoint {
    system: VlcTick,
    stream: VlcTick,
}

impl ClockPoint {
    const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }

    const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }
}

#[derive(Debug, Copy, Clone)]
struct MovingAverage {
    value: f64,
    count: i32,
    range: i32,
}

impl MovingAverage {
    fn new(range: i32) -> Self {
        Self {
            value: 0.0,
            count: 0,
            range: range.max(1),
        }
    }

    fn reset(&mut self) {
        self.value = 0.0;
        self.count = 0;
    }

    fn update(&mut self, sample: f64) {
        let denom = if self.count < self.range {
            self.count += 1;
            self.count
        } else {
            self.range
        };
        if denom <= 1 {
            self.value = sample;
        } else {
            self.value = (self.value * (denom - 1) as f64 + sample) / denom as f64;
        }
    }

    fn get(&self) -> f64 {
        self.value
    }

    fn range(&self) -> i32 {
        self.range
    }

    fn rescale(&mut self, range: i32) {
        self.range = range.max(1);
        if self.count > self.range {
            self.count = self.range;
        }
    }
}

/// Pure-Rust representation of `input_clock_t`, managing clock drift and reception jitters.
///
/// This type is reentrant (via single-threaded mutable access) and not thread-safe.
pub struct InputClock {
    listener: Option<Box<dyn VlcInputClockListener>>,

    // Last point used to detect unexpected stream discontinuities.
    last: ClockPoint,

    // Amount of extra buffering expressed in stream clock.
    buffering_duration: VlcTick,

    // Clock drift estimation.
    next_drift_update: VlcTick,
    drift: MovingAverage,

    // Late observations ring buffer.
    late_values: [VlcTick; INPUT_CLOCK_LATE_COUNT],
    late_index: usize,

    // Reference point.
    reference: ClockPoint,
    has_reference: bool,

    origin_changed: bool,

    // Current modifiers.
    paused: bool,
    rate: f32,
    pts_delay: VlcTick,
    pause_date: VlcTick,
}

/// Upstream type alias matching `typedef struct input_clock_t input_clock_t`.
pub type input_clock_t = InputClock;

impl fmt::Debug for InputClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputClock")
            .field("has_listener", &self.listener.is_some())
            .field("last", &self.last)
            .field("buffering_duration", &self.buffering_duration)
            .field("next_drift_update", &self.next_drift_update)
            .field("drift", &self.drift)
            .field("late_values", &self.late_values)
            .field("late_index", &self.late_index)
            .field("reference", &self.reference)
            .field("has_reference", &self.has_reference)
            .field("origin_changed", &self.origin_changed)
            .field("paused", &self.paused)
            .field("rate", &self.rate)
            .field("pts_delay", &self.pts_delay)
            .field("pause_date", &self.pause_date)
            .finish()
    }
}

impl InputClock {
    /// Creates a new `InputClock` with the given initial playback `rate`.
    ///
    /// Mirrors `input_clock_New`.
    pub fn new(rate: f32) -> VlcResult<Self> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "input_clock rate must be positive and finite, got {rate}"
            )));
        }
        Ok(Self {
            listener: None,
            last: ClockPoint::invalid(),
            buffering_duration: 0,
            next_drift_update: VLC_TICK_INVALID,
            drift: MovingAverage::new(INPUT_CLOCK_MIN_CR_AVERAGE),
            late_values: [0; INPUT_CLOCK_LATE_COUNT],
            late_index: 0,
            reference: ClockPoint::invalid(),
            has_reference: false,
            origin_changed: false,
            paused: false,
            rate,
            pts_delay: 0,
            pause_date: VLC_TICK_INVALID,
        })
    }

    /// Attaches a clock listener to the input clock.
    ///
    /// Can be called only once before the first [`Self::update`].
    /// Mirrors `input_clock_AttachListener`.
    pub fn attach_listener<L: VlcInputClockListener + 'static>(
        &mut self,
        listener: L,
    ) -> VlcResult<()> {
        if self.listener.is_some() {
            return Err(VlcError::InvalidArg(
                "listener is already attached to input clock".into(),
            ));
        }
        if self.has_reference {
            return Err(VlcError::InvalidArg(
                "cannot attach listener after reference point has been set".into(),
            ));
        }
        self.listener = Some(Box::new(listener));
        Ok(())
    }

    /// Updates the input clock with a new clock reference point and returns the
    /// clock update delay (`i_late`).
    ///
    /// Mirrors `input_clock_Update`.
    pub fn update(
        &mut self,
        can_pace_control: bool,
        buffering: bool,
        extra_buffering_allowed: bool,
        clock: VlcTick,
        system: VlcTick,
    ) -> VlcResult<VlcTick> {
        if clock == VLC_TICK_INVALID || system == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "clock and system timestamps must not be VLC_TICK_INVALID".into(),
            ));
        }

        let mut reset_reference = false;
        let mut discontinuity = false;
        let can_pace_control = can_pace_control || buffering;

        if !self.has_reference {
            reset_reference = true;
        } else if !buffering && self.last.stream != VLC_TICK_INVALID {
            if self.last.system == VLC_TICK_INVALID {
                return Err(VlcError::Generic(
                    "invalid last system timestamp while reference is active".into(),
                ));
            }
            let stream_diff = clock - self.last.stream;
            let system_diff = ((system - self.last.system) as f64 * self.rate as f64) as VlcTick;
            let diff = stream_diff - system_diff;

            if (!self.origin_changed && diff > CR_MAX_GAP) || stream_diff < 0 {
                reset_reference = true;
                discontinuity = true;
            }
        }
        self.origin_changed = false;

        if reset_reference {
            self.next_drift_update = VLC_TICK_INVALID;
            self.drift.reset();
            self.has_reference = true;
            self.reference = ClockPoint::new(system, clock);
        }

        if !can_pace_control
            && (self.next_drift_update == VLC_TICK_INVALID || self.next_drift_update < system)
        {
            let converted = self.clock_system_to_stream(system);
            self.drift.update((converted - clock) as f64);
            self.next_drift_update = system + INPUT_CLOCK_DRIFT_UPDATE_INTERVAL;
        }

        if !can_pace_control || reset_reference {
            self.buffering_duration = 0;
        } else if extra_buffering_allowed {
            let duration = (clock - self.last.stream).max(0);
            self.buffering_duration += (duration * CR_BUFFERING_RATE + 255) / 256;
            if self.buffering_duration > CR_BUFFERING_TARGET {
                self.buffering_duration = CR_BUFFERING_TARGET;
            }
        }

        self.last = ClockPoint::new(system, clock);

        let system_expected = self.clock_stream_to_system(clock + self.drift.get() as VlcTick);
        let late = (system - self.pts_delay) - system_expected;
        if late > 0 {
            self.late_values[self.late_index] = late;
            self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        self.notify_listener_update(discontinuity);

        Ok(late)
    }

    /// Resets the drift/reference state of the input clock while preserving jitter estimation.
    ///
    /// Mirrors `input_clock_Reset`.
    pub fn reset(&mut self) {
        self.has_reference = false;
        self.origin_changed = false;
        self.reference = ClockPoint::invalid();
        self.last = ClockPoint::invalid();

        if let Some(ref mut listener) = self.listener {
            listener.reset();
        }
    }

    /// Returns a wakeup deadline used to control the reading speed, or `0` if unsynchronized.
    ///
    /// Mirrors `input_clock_GetWakeup`.
    pub fn get_wakeup(&self) -> VlcTick {
        if self.has_reference {
            self.clock_stream_to_system(
                self.last.stream + self.drift.get() as VlcTick - self.buffering_duration,
            )
        } else {
            0
        }
    }

    /// Changes the current reading/playback rate.
    ///
    /// Mirrors `input_clock_ChangeRate`.
    pub fn change_rate(&mut self, rate: f32) -> VlcResult<()> {
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "input_clock rate must be positive and finite, got {rate}"
            )));
        }
        let old_rate = self.rate;
        self.rate = rate;

        if self.has_reference {
            let span = (self.last.system - self.reference.system) as f64;
            self.reference.system =
                self.last.system - ((span / rate as f64) * old_rate as f64) as VlcTick;
            self.notify_listener_update(false);
        }
        Ok(())
    }

    /// Changes the pause status at `date`.
    ///
    /// Mirrors `input_clock_ChangePause`.
    pub fn change_pause(&mut self, paused: bool, date: VlcTick) -> VlcResult<()> {
        if self.paused == paused {
            return Err(VlcError::InvalidArg(
                "pause state must toggle when calling change_pause".into(),
            ));
        }

        if self.paused {
            let duration = date - self.pause_date;
            if self.has_reference && duration > 0 {
                self.reference.system += duration;
                self.last.system += duration;
                self.notify_listener_update(false);
            }
        }
        self.pause_date = date;
        self.paused = paused;
        Ok(())
    }

    /// Rebases the original system value date (a valid reference point must have been set).
    ///
    /// Mirrors `input_clock_ChangeSystemOrigin`.
    pub fn change_system_origin(&mut self, system: VlcTick) -> VlcResult<()> {
        if !self.has_reference {
            return Err(VlcError::Generic(
                "cannot change system origin without a reference point".into(),
            ));
        }
        self.origin_changed = true;
        let offset = system - self.reference.system - self.clock_get_ts_offset();
        self.reference.system += offset;
        self.last.system += offset;
        self.notify_listener_update(false);
        Ok(())
    }

    /// Returns the current playback rate.
    ///
    /// Mirrors `input_clock_GetRate`.
    pub fn get_rate(&self) -> f32 {
        self.rate
    }

    /// Returns the current clock state, or `VlcError::Generic` if there is no reference point.
    ///
    /// Mirrors `input_clock_GetState`.
    pub fn get_state(&self) -> VlcResult<InputClockState> {
        if !self.has_reference {
            return Err(VlcError::Generic(
                "input clock has no reference point".into(),
            ));
        }
        Ok(InputClockState {
            stream_start: self.reference.stream,
            system_start: self.reference.system,
            stream_duration: self.last.stream - self.reference.stream,
            system_duration: self.last.system - self.reference.system,
        })
    }

    /// Returns the duration of stream buffered as well as how long buffering has been running.
    ///
    /// Mirrors `input_clock_GetBufferingDuration`.
    pub fn get_buffering_duration(&self) -> VlcResult<InputClockBufferingDuration> {
        if !self.has_reference {
            return Err(VlcError::Generic(
                "input clock has no reference point".into(),
            ));
        }
        Ok(InputClockBufferingDuration {
            stream_duration: self.last.stream - self.reference.stream,
            system_duration: self.last.system - self.reference.system,
        })
    }

    /// Returns how long buffering would have been running up to `system_reference`,
    /// or `0` if there is no reference point.
    ///
    /// Mirrors `input_clock_GetSystemDuration`.
    pub fn get_system_duration(&self, system_reference: VlcTick) -> VlcTick {
        if !self.has_reference {
            return 0;
        }
        system_reference - self.reference.system
    }

    /// Sets the minimal configuration for the jitter estimation algorithm.
    ///
    /// Mirrors `input_clock_SetJitter`.
    pub fn set_jitter(&mut self, pts_delay: VlcTick, cr_average: i32) {
        let delay_delta = pts_delay - self.pts_delay;
        let mut adjusted = [0 as VlcTick; INPUT_CLOCK_LATE_COUNT];
        for (i, slot) in adjusted.iter_mut().enumerate() {
            let idx = (self.late_index + 1 + i) % INPUT_CLOCK_LATE_COUNT;
            *slot = (self.late_values[idx] - delay_delta).max(0);
        }

        self.late_values = [0; INPUT_CLOCK_LATE_COUNT];
        self.late_index = 0;

        for &val in &adjusted {
            if val <= 0 {
                continue;
            }
            self.late_values[self.late_index] = val;
            self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        if self.pts_delay < pts_delay {
            self.pts_delay = pts_delay;
        }

        let cr_average = cr_average.max(INPUT_CLOCK_MIN_CR_AVERAGE);
        if self.drift.range() != cr_average {
            self.drift.rescale(cr_average);
        }
    }

    /// Returns an estimation of the `pts_delay` needed to avoid rebuffering.
    ///
    /// Note: in the upstream implementation, `pts_delay` never decreases.
    /// Mirrors `input_clock_GetJitter`.
    pub fn get_jitter(&self) -> VlcTick {
        let p = self.late_values;
        let min_late = p[0].min(p[1]).min(p[2]);
        let max_late = p[0].max(p[1]).max(p[2]);
        let late_median = p[0] + p[1] + p[2] - min_late - max_late;
        self.pts_delay + late_median
    }

    fn clock_stream_to_system(&self, stream: VlcTick) -> VlcTick {
        if !self.has_reference {
            return VLC_TICK_INVALID;
        }
        (((stream - self.reference.stream) as f64) / self.rate as f64) as VlcTick
            + self.reference.system
    }

    fn clock_system_to_stream(&self, system: VlcTick) -> VlcTick {
        (((system - self.reference.system) as f64) * self.rate as f64) as VlcTick
            + self.reference.stream
    }

    fn clock_get_ts_offset(&self) -> VlcTick {
        (self.pts_delay as f64 * (1.0 / self.rate as f64 - 1.0)) as VlcTick
    }

    fn notify_listener_update(&mut self, discontinuity: bool) {
        if self.listener.is_none() {
            return;
        }
        let system_expected = self
            .clock_stream_to_system(self.last.stream + self.drift.get() as VlcTick)
            + self.pts_delay
            + self.clock_get_ts_offset();
        let stream = self.last.stream;
        let rate = self.rate as f64;
        if let Some(ref mut listener) = self.listener {
            let _ = listener.update(system_expected, stream, rate, discontinuity);
        }
    }
}

/// Creates a new `InputClock` (`input_clock_New`).
pub fn input_clock_New(rate: f32) -> VlcResult<InputClock> {
    InputClock::new(rate)
}

/// Attaches a clock listener to `clock` (`input_clock_AttachListener`).
pub fn input_clock_AttachListener<L: VlcInputClockListener + 'static>(
    clock: &mut InputClock,
    listener: L,
) -> VlcResult<()> {
    clock.attach_listener(listener)
}

/// Destroys an `InputClock` (`input_clock_Delete`).
pub fn input_clock_Delete(_clock: InputClock) {}

/// Updates `clock` with a new clock reference point (`input_clock_Update`).
pub fn input_clock_Update(
    clock: &mut InputClock,
    can_pace_control: bool,
    buffering: bool,
    extra_buffering_allowed: bool,
    i_clock: VlcTick,
    i_system: VlcTick,
) -> VlcResult<VlcTick> {
    clock.update(
        can_pace_control,
        buffering,
        extra_buffering_allowed,
        i_clock,
        i_system,
    )
}

/// Resets the drift of `clock` without resetting jitter estimation (`input_clock_Reset`).
pub fn input_clock_Reset(clock: &mut InputClock) {
    clock.reset();
}

/// Returns a wakeup deadline used to control reading speed (`input_clock_GetWakeup`).
pub fn input_clock_GetWakeup(clock: &InputClock) -> VlcTick {
    clock.get_wakeup()
}

/// Changes the reading speed (`input_clock_ChangeRate`).
pub fn input_clock_ChangeRate(clock: &mut InputClock, rate: f32) -> VlcResult<()> {
    clock.change_rate(rate)
}

/// Changes the pause status (`input_clock_ChangePause`).
pub fn input_clock_ChangePause(
    clock: &mut InputClock,
    paused: bool,
    date: VlcTick,
) -> VlcResult<()> {
    clock.change_pause(paused, date)
}

/// Rebases the original system origin date (`input_clock_ChangeSystemOrigin`).
pub fn input_clock_ChangeSystemOrigin(clock: &mut InputClock, system: VlcTick) -> VlcResult<()> {
    clock.change_system_origin(system)
}

/// Returns the current rate (`input_clock_GetRate`).
pub fn input_clock_GetRate(clock: &InputClock) -> f32 {
    clock.get_rate()
}

/// Returns the current clock state (`input_clock_GetState`).
pub fn input_clock_GetState(clock: &InputClock) -> VlcResult<InputClockState> {
    clock.get_state()
}

/// Returns the buffered stream and system durations (`input_clock_GetBufferingDuration`).
pub fn input_clock_GetBufferingDuration(
    clock: &InputClock,
) -> VlcResult<InputClockBufferingDuration> {
    clock.get_buffering_duration()
}

/// Returns how long buffering would have been running up to `system_reference`
/// (`input_clock_GetSystemDuration`).
pub fn input_clock_GetSystemDuration(
    clock: &InputClock,
    system_reference: VlcTick,
) -> VlcTick {
    clock.get_system_duration(system_reference)
}

/// Sets the minimal jitter estimation parameters (`input_clock_SetJitter`).
pub fn input_clock_SetJitter(clock: &mut InputClock, pts_delay: VlcTick, cr_average: i32) {
    clock.set_jitter(pts_delay, cr_average);
}

/// Returns an estimation of the `pts_delay` needed to avoid rebuffering
/// (`input_clock_GetJitter`).
pub fn input_clock_GetJitter(clock: &InputClock) -> VlcTick {
    clock.get_jitter()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Default)]
    struct RecordedEvents {
        updates: Vec<(VlcTick, VlcTick, f64, bool)>,
        resets: usize,
    }

    #[test]
    fn initial_state_and_validation() {
        assert!(input_clock_New(0.0).is_err());
        assert!(input_clock_New(-1.0).is_err());
        assert!(input_clock_New(f32::NAN).is_err());

        let mut clock = input_clock_New(1.0).expect("valid rate should create clock");
        assert_eq!(input_clock_GetRate(&clock), 1.0);
        assert!(input_clock_GetState(&clock).is_err());
        assert!(input_clock_GetBufferingDuration(&clock).is_err());
        assert_eq!(input_clock_GetWakeup(&clock), 0);
        assert_eq!(input_clock_GetSystemDuration(&clock, 5_000_000), 0);

        assert!(
            input_clock_Update(&mut clock, true, false, false, VLC_TICK_INVALID, 1_000_000)
                .is_err()
        );
        assert!(
            input_clock_Update(&mut clock, true, false, false, 1_000_000, VLC_TICK_INVALID)
                .is_err()
        );
    }

    #[test]
    fn listener_callbacks_and_state_progression() {
        let log = Rc::new(RefCell::new(RecordedEvents::default()));
        let log_u = Rc::clone(&log);
        let log_r = Rc::clone(&log);

        let cbs = vlc_input_clock_cbs::new(
            move |ck_system, ck_stream, rate, discontinuity| {
                log_u
                    .borrow_mut()
                    .updates
                    .push((ck_system, ck_stream, rate, discontinuity));
                0
            },
            Some(Box::new(move || {
                log_r.borrow_mut().resets += 1;
            })),
        );

        let mut clock = input_clock_New(1.0).unwrap();
        input_clock_AttachListener(&mut clock, cbs).unwrap();

        // Attaching a second listener must fail.
        let dup = vlc_input_clock_cbs::new(|_, _, _, _| 0, None);
        assert!(input_clock_AttachListener(&mut clock, dup).is_err());

        let t0 = vlc_tick_from_sec(10);
        let s0 = vlc_tick_from_sec(100);
        let late0 = input_clock_Update(&mut clock, true, false, false, t0, s0).unwrap();
        assert_eq!(late0, 0);

        let t1 = t0 + vlc_tick_from_ms(50);
        let s1 = s0 + vlc_tick_from_ms(50);
        let late1 = input_clock_Update(&mut clock, true, false, true, t1, s1).unwrap();
        assert_eq!(late1, 0);

        let state = input_clock_GetState(&clock).unwrap();
        assert_eq!(state.stream_start, t0);
        assert_eq!(state.system_start, s0);
        assert_eq!(state.stream_duration, vlc_tick_from_ms(50));
        assert_eq!(state.system_duration, vlc_tick_from_ms(50));

        let buf = input_clock_GetBufferingDuration(&clock).unwrap();
        assert_eq!(buf.stream_duration, vlc_tick_from_ms(50));
        assert_eq!(buf.system_duration, vlc_tick_from_ms(50));
        assert_eq!(
            input_clock_GetSystemDuration(&clock, s0 + vlc_tick_from_ms(120)),
            vlc_tick_from_ms(120)
        );
        assert!(input_clock_GetWakeup(&clock) < s1);

        input_clock_Reset(&mut clock);
        assert!(input_clock_GetState(&clock).is_err());
        assert_eq!(log.borrow().updates.len(), 2);
        assert_eq!(log.borrow().resets, 1);
    }

    #[test]
    fn discontinuity_detection_and_origin_pause_rate_changes() {
        let discontinuities = Rc::new(RefCell::new(Vec::<bool>::new()));
        let disc_clone = Rc::clone(&discontinuities);

        let mut clock = input_clock_New(1.0).unwrap();
        input_clock_AttachListener(
            &mut clock,
            vlc_input_clock_cbs::new(
                move |_, _, _, discontinuity| {
                    disc_clone.borrow_mut().push(discontinuity);
                    0
                },
                None,
            ),
        )
        .unwrap();

        let s0 = vlc_tick_from_sec(10);
        let t0 = vlc_tick_from_sec(1);
        input_clock_Update(&mut clock, true, false, false, t0, s0).unwrap();

        // Jump stream by more than CR_MAX_GAP (300 ms) without system advance -> discontinuity.
        let t1 = t0 + CR_MAX_GAP + vlc_tick_from_ms(100);
        let s1 = s0 + vlc_tick_from_ms(10);
        input_clock_Update(&mut clock, true, false, false, t1, s1).unwrap();
        assert_eq!(*discontinuities.borrow(), vec![false, true]);

        // Pause and resume 500 ms later shifts reference and last system timestamps.
        input_clock_ChangePause(&mut clock, true, s1 + vlc_tick_from_ms(20)).unwrap();
        assert!(input_clock_ChangePause(&mut clock, true, s1 + vlc_tick_from_ms(30)).is_err());
        input_clock_ChangePause(&mut clock, false, s1 + vlc_tick_from_ms(520)).unwrap();

        let state_after_pause = input_clock_GetState(&clock).unwrap();
        assert_eq!(state_after_pause.system_start, s1 + vlc_tick_from_ms(500));

        // Change rate and verify getter + system origin rebase.
        input_clock_ChangeRate(&mut clock, 2.0).unwrap();
        assert_eq!(input_clock_GetRate(&clock), 2.0);
        let new_origin = vlc_tick_from_sec(50);
        input_clock_ChangeSystemOrigin(&mut clock, new_origin).unwrap();
        let state_after_origin = input_clock_GetState(&clock).unwrap();
        assert_eq!(state_after_origin.system_start, new_origin);
    }

    #[test]
    fn jitter_estimation_median_and_pts_delay() {
        let mut clock = input_clock_New(1.0).unwrap();
        input_clock_SetJitter(&mut clock, vlc_tick_from_ms(100), 20);
        assert_eq!(input_clock_GetJitter(&clock), vlc_tick_from_ms(100));

        let s0 = vlc_tick_from_sec(1);
        let t0 = vlc_tick_from_sec(1);
        input_clock_Update(&mut clock, true, false, false, t0, s0).unwrap();

        // Feed three late observations: 40 ms, 120 ms, 60 ms -> median is 60 ms.
        // Note: late = (system - pts_delay) - expected, so expected + 100ms + late_delta.
        let s1 = s0 + vlc_tick_from_ms(100) + vlc_tick_from_ms(140);
        let late1 = input_clock_Update(&mut clock, true, false, false, t0 + vlc_tick_from_ms(100), s1).unwrap();
        assert_eq!(late1, vlc_tick_from_ms(40));

        let s2 = s0 + vlc_tick_from_ms(200) + vlc_tick_from_ms(220);
        let late2 = input_clock_Update(&mut clock, true, false, false, t0 + vlc_tick_from_ms(200), s2).unwrap();
        assert_eq!(late2, vlc_tick_from_ms(120));

        let s3 = s0 + vlc_tick_from_ms(300) + vlc_tick_from_ms(160);
        let late3 = input_clock_Update(&mut clock, true, false, false, t0 + vlc_tick_from_ms(300), s3).unwrap();
        assert_eq!(late3, vlc_tick_from_ms(60));

        assert_eq!(
            input_clock_GetJitter(&clock),
            vlc_tick_from_ms(100) + vlc_tick_from_ms(60)
        );

        // Increasing pts_delay by 20 ms shifts prior late values down by 20 ms (40->20, 120->100, 60->40 -> median 40).
        input_clock_SetJitter(&mut clock, vlc_tick_from_ms(120), 20);
        assert_eq!(
            input_clock_GetJitter(&clock),
            vlc_tick_from_ms(120) + vlc_tick_from_ms(40)
        );
    }
}
