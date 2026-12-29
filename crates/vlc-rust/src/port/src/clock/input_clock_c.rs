//! Pure-Rust port of `videolan/vlc` `src/clock/input_clock.c`
//! (with `src/clock/input_clock.h` and `src/clock/clock_internal.{h,c}` primitives).
//!
//! Upstream provenance:
//! - Original file: `src/clock/input_clock.c` (~546 LOC)
//! - Copyright (C) 1999-2018 VLC authors and VideoLAN
//! - Copyright (C) 2008 Laurent Aimar
//! - Copyright (C) 2023-2025 Alexandre Janniaux
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use crate::prelude::*;

/// Latency introduced on DVDs with CR == 0 on chapter change (300 ms).
pub const CR_MEAN_PTS_GAP: VlcTick = vlc_tick_from_ms(300);

/// Maximum allowed clock gap before declaring an unexpected stream discontinuity.
pub const CR_MAX_GAP: VlcTick = CR_MEAN_PTS_GAP;

/// Rate (in 1/256) at which we read faster to increase internal buffering
/// when the input pace is controlled.
pub const CR_BUFFERING_RATE: i64 = 48;

/// Extra internal buffer target value (100 ms).
pub const CR_BUFFERING_TARGET: VlcTick = vlc_tick_from_ms(100);

/// Number of late observations retained for median jitter estimation.
pub const INPUT_CLOCK_LATE_COUNT: usize = 3;

/// Default initial sample range for clock drift averaging (`AvgInit(&cl->drift, 10)`).
pub const CR_DEFAULT_AVERAGE: i32 = 10;

/// Interval between consecutive clock drift updates when pace is uncontrolled (200 ms).
pub const CR_DRIFT_UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(200);

/// A paired `(system, stream)` clock reference point (`clock_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

impl ClockPoint {
    /// Creates a clock point (`clock_point_Create`).
    pub const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }

    /// Creates an invalid clock point (`VLC_TICK_INVALID`, `VLC_TICK_INVALID`).
    pub const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }
}

impl Default for ClockPoint {
    fn default() -> Self {
        Self::invalid()
    }
}

/// Long-term moving average filter (`average_t` from `clock_internal.c`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Average {
    pub value: f64,
    pub count: i32,
    pub range: i32,
}

impl Average {
    /// Initializes a moving average with the given sample `range` (`AvgInit`).
    pub fn new(range: i32) -> Self {
        Self {
            value: 0.0,
            count: 0,
            range: range.max(1),
        }
    }

    /// Resets the average to zero (`AvgReset`).
    pub fn reset(&mut self) {
        self.value = 0.0;
        self.count = 0;
    }

    /// Resets the average and fills it with `value` (`AvgResetAndFill`).
    pub fn reset_and_fill(&mut self, value: f64) {
        self.value = value;
        self.count = self.range;
    }

    /// Updates the moving average with a new sample (`AvgUpdate`).
    pub fn update(&mut self, value: f64) {
        let new_value_weight = 1.0_f64;
        let (average_weight, divider) = if self.count < self.range {
            let prev = self.count;
            self.count += 1;
            (prev, self.count)
        } else {
            (self.range - 1, self.range)
        };

        let tmp = (average_weight as f64) * self.value + new_value_weight * value;
        self.value = if divider > 0 { tmp / (divider as f64) } else { 0.0 };
    }

    /// Returns the current moving average (`AvgGet`).
    pub fn get(&self) -> f64 {
        self.value
    }

    /// Rescales the moving average window to `range` (`AvgRescale`).
    pub fn rescale(&mut self, range: i32) {
        let new_range = range.max(1);
        let tmp = self.value * (self.range as f64);
        self.range = new_range;
        self.value = tmp / (self.range as f64);
    }
}

/// Listener callbacks for `InputClock` (`struct vlc_input_clock_cbs`).
pub trait InputClockListener {
    /// Notifies the listener that buffering made progress.
    /// Returns how much time playback has drifted from the main clock.
    fn update(
        &mut self,
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    ) -> VlcTick;

    /// Notifies the listener that buffering needed a reset.
    fn reset(&mut self) {}
}

/// Snapshot of the current input clock reference and duration (`input_clock_GetState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputClockState {
    pub stream_start: VlcTick,
    pub system_start: VlcTick,
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

/// Buffering durations in stream and system clocks (`input_clock_GetBufferingDuration`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BufferingDuration {
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

/// Late statistics ring buffer inside `InputClock`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct LateStats {
    values: [VlcTick; INPUT_CLOCK_LATE_COUNT],
    index: usize,
}

impl Default for LateStats {
    fn default() -> Self {
        Self {
            values: [0; INPUT_CLOCK_LATE_COUNT],
            index: 0,
        }
    }
}

/// Optional warning log callback mirroring `struct vlc_logger *`.
pub type InputClockLogFn = Box<dyn FnMut(&str)>;

/// Input clock/system date converter and stream synchronization manager (`input_clock_t`).
pub struct InputClock {
    logger: Option<InputClockLogFn>,
    listener: Option<Box<dyn InputClockListener>>,

    /// Last point, used to detect unexpected stream discontinuities.
    last: ClockPoint,

    /// Amount of extra buffering expressed in stream clock.
    buffering_duration: VlcTick,

    /// Clock drift state.
    next_drift_update: VlcTick,
    drift: Average,

    /// Late statistics.
    late: LateStats,

    /// Reference point.
    ref_point: ClockPoint,
    has_reference: bool,

    origin_changed: bool,

    /// Current modifiers.
    paused: bool,
    rate: f32,
    pts_delay: VlcTick,
    pause_date: VlcTick,
}

pub type input_clock_t = InputClock;

impl InputClock {
    /// Creates a new `InputClock` with the given playback `rate` (`input_clock_New`).
    pub fn new(rate: f32) -> Self {
        Self {
            logger: None,
            listener: None,
            last: ClockPoint::invalid(),
            buffering_duration: 0,
            next_drift_update: VLC_TICK_INVALID,
            drift: Average::new(CR_DEFAULT_AVERAGE),
            late: LateStats::default(),
            ref_point: ClockPoint::invalid(),
            has_reference: false,
            origin_changed: false,
            paused: false,
            rate,
            pts_delay: 0,
            pause_date: VLC_TICK_INVALID,
        }
    }

    /// Creates a new `InputClock` with an optional warning logger callback.
    pub fn with_logger(rate: f32, logger: InputClockLogFn) -> Self {
        let mut clock = Self::new(rate);
        clock.logger = Some(logger);
        clock
    }

    /// Sets or replaces the warning logger callback.
    pub fn set_logger(&mut self, logger: Option<InputClockLogFn>) {
        self.logger = logger;
    }

    fn warn(&mut self, msg: &str) {
        if let Some(logger) = self.logger.as_mut() {
            logger(msg);
        }
    }

    /// Attaches a clock listener (`input_clock_AttachListener`).
    ///
    /// Panics if a listener is already attached or if a reference point has already been set,
    /// matching the upstream `assert(cbs && cl->listener.cbs == NULL)` and `assert(!cl->b_has_reference)`.
    pub fn attach_listener(&mut self, listener: impl InputClockListener + 'static) {
        assert!(self.listener.is_none(), "input_clock listener already attached");
        assert!(!self.has_reference, "input_clock already has a reference");
        self.listener = Some(Box::new(listener));
    }

    /// Fallible variant of `attach_listener` returning `VlcResult<()>`.
    pub fn try_attach_listener(&mut self, listener: impl InputClockListener + 'static) -> VlcResult<()> {
        if self.listener.is_some() {
            return Err(VlcError::InvalidArg(
                "input_clock listener already attached".to_string(),
            ));
        }
        if self.has_reference {
            return Err(VlcError::InvalidArg(
                "input_clock already has a reference".to_string(),
            ));
        }
        self.listener = Some(Box::new(listener));
        Ok(())
    }

    /// Updates the input clock with a new `(ck_stream, ck_system)` reference point
    /// and returns the clock update lateness (`input_clock_Update`).
    pub fn update(
        &mut self,
        can_pace_control: bool,
        buffering: bool,
        extra_buffering_allowed: bool,
        ck_stream: VlcTick,
        ck_system: VlcTick,
    ) -> VlcTick {
        let mut reset_reference = false;
        let mut discontinuity = false;

        let effective_pace_control = can_pace_control || buffering;

        assert!(ck_stream != VLC_TICK_INVALID && ck_system != VLC_TICK_INVALID);

        if !self.has_reference {
            reset_reference = true;
        } else if !buffering && self.last.stream != VLC_TICK_INVALID {
            assert!(self.last.system != VLC_TICK_INVALID);

            // Compare both stream and system times for discontinuity.
            // A big stream diff is OK if we have the same system diff.
            let stream_diff = ck_stream - self.last.stream;
            let system_diff = ((ck_system - self.last.system) as f64 * (self.rate as f64)) as VlcTick;
            let diff = stream_diff - system_diff;

            // A discontinuity happens if stream timings increase much more than
            // system timings or if the stream is going backward.
            // Do not compare system timings if the origin has just been changed.
            if (!self.origin_changed && diff > CR_MAX_GAP) || stream_diff < 0 {
                self.warn(&format!(
                    "clock gap, unexpected stream discontinuity: system_diff: {system_diff} stream_diff: {stream_diff}"
                ));
                self.warn(
                    "feeding synchro with a new reference point trying to recover from clock gap",
                );
                reset_reference = true;
                discontinuity = true;
            }
        }
        self.origin_changed = false;

        if reset_reference {
            self.next_drift_update = VLC_TICK_INVALID;
            self.drift.reset();

            // Feed synchro with a new reference point.
            self.has_reference = true;
            self.ref_point = ClockPoint::new(ck_system, ck_stream);
        }

        // Compute the drift between the stream clock and the system clock
        // when we don't control the source pace.
        if !effective_pace_control && self.next_drift_update < ck_system {
            let converted = self.clock_system_to_stream(ck_system);
            self.drift.update((converted - ck_stream) as f64);
            self.next_drift_update = ck_system + CR_DRIFT_UPDATE_INTERVAL;
        }

        // Update the extra buffering value.
        if !effective_pace_control || reset_reference {
            self.buffering_duration = 0;
        } else if extra_buffering_allowed {
            // Try to bufferize more than necessary by reading
            // CR_BUFFERING_RATE/256 faster until we reach CR_BUFFERING_TARGET.
            let duration = (ck_stream - self.last.stream).max(0);
            self.buffering_duration += (duration * CR_BUFFERING_RATE + 255) / 256;
            if self.buffering_duration > CR_BUFFERING_TARGET {
                self.buffering_duration = CR_BUFFERING_TARGET;
            }
        }

        self.last = ClockPoint::new(ck_system, ck_stream);

        // It does not take decoder latency into account, which is not the goal here.
        let expected_stream = (ck_stream as f64 + self.drift.get()) as VlcTick;
        let system_expected = self.clock_stream_to_system(expected_stream);
        let late = (ck_system - self.pts_delay) - system_expected;
        if late > 0 {
            self.late.values[self.late.index] = late;
            self.late.index = (self.late.index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        self.update_listener(discontinuity);

        late
    }

    /// Resets the clock reference and drift without resetting jitter estimation (`input_clock_Reset`).
    pub fn reset(&mut self) {
        self.has_reference = false;
        self.origin_changed = false;
        self.ref_point = ClockPoint::invalid();
        self.last = ClockPoint::invalid();

        if let Some(listener) = self.listener.as_mut() {
            listener.reset();
        }
    }

    /// Changes the playback rate and adjusts the reference point seamlessly (`input_clock_ChangeRate`).
    pub fn change_rate(&mut self, rate: f32) {
        let old_rate = self.rate;
        self.rate = rate;

        if self.has_reference {
            // Move the reference point as if we were playing at the new rate from the start.
            let sys_elapsed = (self.last.system - self.ref_point.system) as f64;
            self.ref_point.system =
                self.last.system - ((sys_elapsed / (rate as f64)) * (old_rate as f64)) as VlcTick;

            self.update_listener(false);
        }
    }

    /// Changes the pause status and shifts reference timestamps on resume (`input_clock_ChangePause`).
    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        assert!(self.paused != paused);

        if self.paused {
            let duration = date - self.pause_date;

            if self.has_reference && duration > 0 {
                self.ref_point.system += duration;
                self.last.system += duration;

                self.update_listener(false);
            }
        }
        self.pause_date = date;
        self.paused = paused;
    }

    /// Returns a system deadline used to pace reading (`input_clock_GetWakeup`).
    pub fn get_wakeup(&self) -> VlcTick {
        let mut wakeup = 0;

        if self.has_reference {
            let target_stream =
                ((self.last.stream as f64 + self.drift.get()) as VlcTick) - self.buffering_duration;
            wakeup = self.clock_stream_to_system(target_stream);
        }

        wakeup
    }

    /// Returns the current playback rate (`input_clock_GetRate`).
    pub fn get_rate(&self) -> f32 {
        self.rate
    }

    /// Returns the current clock state, or `VlcError::Generic` if no reference is set (`input_clock_GetState`).
    pub fn get_state(&self) -> VlcResult<InputClockState> {
        if !self.has_reference {
            return Err(VlcError::Generic("no reference point".to_string()));
        }

        Ok(InputClockState {
            stream_start: self.ref_point.stream,
            system_start: self.ref_point.system,
            stream_duration: self.last.stream - self.ref_point.stream,
            system_duration: self.last.system - self.ref_point.system,
        })
    }

    /// Returns the stream and system buffering durations (`input_clock_GetBufferingDuration`).
    pub fn get_buffering_duration(&self) -> VlcResult<BufferingDuration> {
        if !self.has_reference {
            return Err(VlcError::Generic("no reference point".to_string()));
        }

        Ok(BufferingDuration {
            stream_duration: self.last.stream - self.ref_point.stream,
            system_duration: self.last.system - self.ref_point.system,
        })
    }

    /// Returns how long buffering has been running up to `system_reference` (`input_clock_GetSystemDuration`).
    pub fn get_system_duration(&self, system_reference: VlcTick) -> VlcTick {
        if !self.has_reference {
            return 0;
        }

        system_reference - self.ref_point.system
    }

    /// Rebases the original system origin date (`input_clock_ChangeSystemOrigin`).
    pub fn change_system_origin(&mut self, system: VlcTick) {
        assert!(self.has_reference);
        self.origin_changed = true;

        let offset = system - self.ref_point.system - self.clock_get_ts_offset();

        self.ref_point.system += offset;
        self.last.system += offset;

        self.update_listener(false);
    }

    /// Configures minimum PTS delay and CR average range for jitter estimation (`input_clock_SetJitter`).
    pub fn set_jitter(&mut self, pts_delay: VlcTick, mut cr_average: i32) {
        // Update late observations.
        let delay_delta = pts_delay - self.pts_delay;
        let mut late = [0 as VlcTick; INPUT_CLOCK_LATE_COUNT];
        for (i, slot) in late.iter_mut().enumerate() {
            let src_idx = (self.late.index + 1 + i) % INPUT_CLOCK_LATE_COUNT;
            *slot = (self.late.values[src_idx] - delay_delta).max(0);
        }

        self.late.values = [0; INPUT_CLOCK_LATE_COUNT];
        self.late.index = 0;

        for &val in &late {
            if val <= 0 {
                continue;
            }
            self.late.values[self.late.index] = val;
            self.late.index = (self.late.index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        // Only increase pts_delay over time (see upstream note).
        if self.pts_delay < pts_delay {
            self.pts_delay = pts_delay;
        }

        if cr_average < CR_DEFAULT_AVERAGE {
            cr_average = CR_DEFAULT_AVERAGE;
        }

        if self.drift.range != cr_average {
            self.drift.rescale(cr_average);
        }
    }

    /// Returns an estimation of the `pts_delay` needed to avoid rebuffering (`input_clock_GetJitter`).
    pub fn get_jitter(&self) -> VlcTick {
        const _: () = assert!(
            INPUT_CLOCK_LATE_COUNT == 3,
            "unsupported INPUT_CLOCK_LATE_COUNT"
        );
        // Median of the last 3 late values rejects single-sample outliers.
        let mut sorted = self.late.values;
        sorted.sort_unstable();
        let late_median = sorted[1];

        self.pts_delay + late_median
    }

    /// Returns whether a reference point has been established.
    pub fn has_reference(&self) -> bool {
        self.has_reference
    }

    /// Returns the current drift average in stream ticks.
    pub fn get_drift(&self) -> f64 {
        self.drift.get()
    }

    /// Returns the current extra buffering duration in stream ticks.
    pub fn get_extra_buffering(&self) -> VlcTick {
        self.buffering_duration
    }

    fn update_listener(&mut self, discontinuity: bool) {
        if self.listener.is_none() {
            return;
        }

        let stream_with_drift = (self.last.stream as f64 + self.drift.get()) as VlcTick;
        let system_expected = self.clock_stream_to_system(stream_with_drift)
            + self.pts_delay
            + self.clock_get_ts_offset();
        let last_stream = self.last.stream;
        let rate = self.rate as f64;

        if let Some(listener) = self.listener.as_mut() {
            let _ignored_drift = listener.update(system_expected, last_stream, rate, discontinuity);
        }
    }

    /// Converts a movie/stream clock tick to a system date (`ClockStreamToSystem`).
    pub fn clock_stream_to_system(&self, stream: VlcTick) -> VlcTick {
        if !self.has_reference {
            return VLC_TICK_INVALID;
        }

        (((stream - self.ref_point.stream) as f64) / (self.rate as f64)) as VlcTick
            + self.ref_point.system
    }

    /// Converts a system date to a movie/stream clock tick (`ClockSystemToStream`).
    pub fn clock_system_to_stream(&self, system: VlcTick) -> VlcTick {
        assert!(self.has_reference);
        (((system - self.ref_point.system) as f64) * (self.rate as f64)) as VlcTick
            + self.ref_point.stream
    }

    /// Returns timestamp display offset due to ref/last modified on rate changes (`ClockGetTsOffset`).
    fn clock_get_ts_offset(&self) -> VlcTick {
        ((self.pts_delay as f64) * (1.0_f64 / (self.rate as f64) - 1.0_f64)) as VlcTick
    }
}

/// C-API compatible wrapper: `input_clock_New`.
pub fn input_clock_New(logger: Option<InputClockLogFn>, rate: f32) -> Box<InputClock> {
    let mut clock = InputClock::new(rate);
    clock.set_logger(logger);
    Box::new(clock)
}

/// C-API compatible wrapper: `input_clock_Delete`.
pub fn input_clock_Delete(_cl: Box<InputClock>) {}

/// C-API compatible wrapper: `input_clock_AttachListener`.
pub fn input_clock_AttachListener(cl: &mut InputClock, listener: impl InputClockListener + 'static) {
    cl.attach_listener(listener);
}

/// C-API compatible wrapper: `input_clock_Update`.
pub fn input_clock_Update(
    cl: &mut InputClock,
    can_pace_control: bool,
    buffering: bool,
    extra_buffering_allowed: bool,
    ck_stream: VlcTick,
    ck_system: VlcTick,
) -> VlcTick {
    cl.update(
        can_pace_control,
        buffering,
        extra_buffering_allowed,
        ck_stream,
        ck_system,
    )
}

/// C-API compatible wrapper: `input_clock_Reset`.
pub fn input_clock_Reset(cl: &mut InputClock) {
    cl.reset();
}

/// C-API compatible wrapper: `input_clock_ChangeRate`.
pub fn input_clock_ChangeRate(cl: &mut InputClock, rate: f32) {
    cl.change_rate(rate);
}

/// C-API compatible wrapper: `input_clock_ChangePause`.
pub fn input_clock_ChangePause(cl: &mut InputClock, paused: bool, date: VlcTick) {
    cl.change_pause(paused, date);
}

/// C-API compatible wrapper: `input_clock_GetWakeup`.
pub fn input_clock_GetWakeup(cl: &InputClock) -> VlcTick {
    cl.get_wakeup()
}

/// C-API compatible wrapper: `input_clock_GetRate`.
pub fn input_clock_GetRate(cl: &InputClock) -> f32 {
    cl.get_rate()
}

/// C-API compatible wrapper: `input_clock_GetState`.
pub fn input_clock_GetState(cl: &InputClock) -> VlcResult<InputClockState> {
    cl.get_state()
}

/// C-API compatible wrapper: `input_clock_GetBufferingDuration`.
pub fn input_clock_GetBufferingDuration(cl: &InputClock) -> VlcResult<BufferingDuration> {
    cl.get_buffering_duration()
}

/// C-API compatible wrapper: `input_clock_GetSystemDuration`.
pub fn input_clock_GetSystemDuration(cl: &InputClock, system_reference: VlcTick) -> VlcTick {
    cl.get_system_duration(system_reference)
}

/// C-API compatible wrapper: `input_clock_ChangeSystemOrigin`.
pub fn input_clock_ChangeSystemOrigin(cl: &mut InputClock, system: VlcTick) {
    cl.change_system_origin(system);
}

/// C-API compatible wrapper: `input_clock_SetJitter`.
pub fn input_clock_SetJitter(cl: &mut InputClock, pts_delay: VlcTick, cr_average: i32) {
    cl.set_jitter(pts_delay, cr_average);
}

/// C-API compatible wrapper: `input_clock_GetJitter`.
pub fn input_clock_GetJitter(cl: &InputClock) -> VlcTick {
    cl.get_jitter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Clone, PartialEq)]
    struct ListenerEvent {
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    }

    #[derive(Default)]
    struct MockListener {
        events: Rc<RefCell<Vec<ListenerEvent>>>,
        resets: Rc<RefCell<usize>>,
    }

    impl InputClockListener for MockListener {
        fn update(
            &mut self,
            ck_system: VlcTick,
            ck_stream: VlcTick,
            rate: f64,
            discontinuity: bool,
        ) -> VlcTick {
            self.events.borrow_mut().push(ListenerEvent {
                ck_system,
                ck_stream,
                rate,
                discontinuity,
            });
            0
        }

        fn reset(&mut self) {
            *self.resets.borrow_mut() += 1;
        }
    }

    #[test]
    fn constants_and_initial_state() {
        assert_eq!(CR_MEAN_PTS_GAP, 300_000);
        assert_eq!(CR_MAX_GAP, 300_000);
        assert_eq!(CR_BUFFERING_RATE, 48);
        assert_eq!(CR_BUFFERING_TARGET, 100_000);
        assert_eq!(INPUT_CLOCK_LATE_COUNT, 3);

        let clock = InputClock::new(1.0);
        assert_eq!(clock.get_rate(), 1.0);
        assert_eq!(clock.get_wakeup(), 0);
        assert_eq!(clock.get_system_duration(500_000), 0);
        assert!(clock.get_state().is_err());
        assert!(clock.get_buffering_duration().is_err());
        assert_eq!(
            clock.clock_stream_to_system(vlc_tick_from_sec(1)),
            VLC_TICK_INVALID
        );
    }

    #[test]
    fn update_buffering_and_durations() {
        let mut clock = InputClock::new(1.0);

        let late1 = clock.update(true, true, true, 1_000_000, 10_000_000);
        assert_eq!(late1, 0);
        assert_eq!(clock.get_extra_buffering(), 0);

        let late2 = clock.update(true, true, true, 1_500_000, 10_500_000);
        assert_eq!(late2, 0);
        // (500_000 * 48 + 255) / 256 = 93_750 < 100_000
        assert_eq!(clock.get_extra_buffering(), 93_750);

        let _late3 = clock.update(true, true, true, 2_000_000, 11_000_000);
        // Clamped at CR_BUFFERING_TARGET
        assert_eq!(clock.get_extra_buffering(), CR_BUFFERING_TARGET);
        assert_eq!(clock.get_wakeup(), 11_000_000 - CR_BUFFERING_TARGET);

        let state = clock.get_state().expect("reference should be set");
        assert_eq!(state.stream_start, 1_000_000);
        assert_eq!(state.system_start, 10_000_000);
        assert_eq!(state.stream_duration, 1_000_000);
        assert_eq!(state.system_duration, 1_000_000);

        let buf = clock
            .get_buffering_duration()
            .expect("reference should be set");
        assert_eq!(buf.stream_duration, 1_000_000);
        assert_eq!(buf.system_duration, 1_000_000);
        assert_eq!(clock.get_system_duration(12_500_000), 2_500_000);
    }

    #[test]
    fn discontinuity_detection_and_origin_change() {
        let events = Rc::new(RefCell::new(Vec::new()));
        let resets = Rc::new(RefCell::new(0));
        let warnings = Rc::new(RefCell::new(Vec::<String>::new()));
        let warnings_sink = Rc::clone(&warnings);

        let mut clock = InputClock::with_logger(
            1.0,
            Box::new(move |msg| warnings_sink.borrow_mut().push(msg.to_string())),
        );
        clock.attach_listener(MockListener {
            events: Rc::clone(&events),
            resets: Rc::clone(&resets),
        });

        clock.update(true, false, false, 1_000_000, 10_000_000);
        assert!(!events.borrow()[0].discontinuity);

        // Stream advances 500 ms more than system (> CR_MAX_GAP = 300 ms) -> discontinuity
        clock.update(true, false, false, 1_600_000, 10_100_000);
        assert!(events.borrow()[1].discontinuity);
        assert_eq!(warnings.borrow().len(), 2);

        // After change_system_origin, a large forward stream jump is not treated as a gap
        clock.change_system_origin(15_000_000);
        let state = clock.get_state().unwrap();
        assert_eq!(state.system_start, 15_000_000);

        clock.update(true, false, false, 2_500_000, 15_200_000);
        assert!(!events.borrow().last().unwrap().discontinuity);

        // Backward stream jump always triggers discontinuity
        clock.update(true, false, false, 2_400_000, 15_300_000);
        assert!(events.borrow().last().unwrap().discontinuity);

        clock.reset();
        assert_eq!(*resets.borrow(), 1);
        assert!(clock.get_state().is_err());
    }

    #[test]
    fn rate_and_pause_adjustments() {
        let mut clock = InputClock::new(1.0);
        clock.update(true, false, false, 1_000_000, 10_000_000);
        clock.update(true, false, false, 2_000_000, 11_000_000);

        // Pause for 500 ms
        clock.change_pause(true, 11_100_000);
        clock.change_pause(false, 11_600_000);
        let state = clock.get_state().unwrap();
        assert_eq!(state.system_start, 10_500_000);
        assert_eq!(state.system_duration, 1_000_000);

        // Double playback rate: 1_000_000 stream ticks now map to 500_000 system ticks
        clock.change_rate(2.0);
        assert_eq!(clock.get_rate(), 2.0);
        assert_eq!(clock.clock_stream_to_system(3_000_000), 12_000_000);
    }

    #[test]
    fn jitter_median_and_drift_rescale() {
        let mut clock = InputClock::new(1.0);
        clock.set_jitter(vlc_tick_from_ms(100), 5);
        // CR_DEFAULT_AVERAGE = 10 clamps cr_average < 10
        assert_eq!(clock.drift.range, 10);

        // Establish reference at stream=1s, system=10s
        clock.update(true, false, false, 1_000_000, 10_000_000);

        // Feed three late observations: 120ms, 400ms (outlier), 140ms
        // late = (ck_system - pts_delay) - expected_system (with pts_delay = 100ms)
        let l1 = clock.update(true, false, false, 2_000_000, 11_220_000);
        let l2 = clock.update(true, false, false, 3_000_000, 12_500_000);
        let l3 = clock.update(true, false, false, 4_000_000, 13_240_000);
        assert_eq!(l1, vlc_tick_from_ms(120));
        assert_eq!(l2, vlc_tick_from_ms(400));
        assert_eq!(l3, vlc_tick_from_ms(140));

        // Median of [120ms, 400ms, 140ms] is 140ms -> jitter = 100ms + 140ms = 240ms
        assert_eq!(clock.get_jitter(), vlc_tick_from_ms(240));

        // pts_delay cannot decrease via set_jitter
        clock.set_jitter(vlc_tick_from_ms(50), 20);
        assert_eq!(clock.pts_delay, vlc_tick_from_ms(100));
        assert_eq!(clock.drift.range, 20);
    }
}
