//! Pure-Rust port of `videolan/vlc` `src/clock/test/input_clock.c`.
//!
//! Upstream provenance:
//! - File: `src/clock/test/input_clock.c` (with supporting self-contained
//!   `input_clock` / `clock` types from `src/clock/input_clock.{h,c}`,
//!   `src/clock/clock.h`, and `src/clock/clock_internal.h`)
//! - Copyright (C) 1999-2025 VLC authors, VideoLAN, Laurent Aimar,
//!   Christophe Massiot, and Alexandre Janniaux <ajanni@videolabs.io>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::cell::RefCell;
use std::rc::Rc;

use crate::prelude::*;

/// Module identifier exported by upstream `src/clock/test/input_clock.c`.
pub const VLC_MODULE_NAME: &str = "test_input_clock";

/// Latency gap threshold for detecting unexpected stream discontinuities (300 ms).
pub const CR_MEAN_PTS_GAP: VlcTick = vlc_tick_from_ms(300);

/// Maximum tolerated clock gap before resetting the input clock reference.
pub const CR_MAX_GAP: VlcTick = CR_MEAN_PTS_GAP;

/// Rate (in 1/256) at which extra buffering is accumulated when pace control is available.
pub const CR_BUFFERING_RATE: i64 = 48;

/// Maximum extra internal buffering target (100 ms).
pub const CR_BUFFERING_TARGET: VlcTick = vlc_tick_from_ms(100);

/// Number of late observations retained for median jitter estimation.
pub const INPUT_CLOCK_LATE_COUNT: usize = 3;

/// Log severity levels mirroring VLC message types.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcLogType {
    Info = 0,
    Err = 1,
    Warn = 2,
    Dbg = 3,
}

/// Logger callback interface mirroring `struct vlc_logger_operations`.
pub trait VlcLoggerOps {
    fn log(&mut self, log_type: VlcLogType, module: &str, message: &str);
}

/// Standard-error logger mirroring `LoggerLog` in `src/clock/test/input_clock.c`.
#[derive(Debug, Default, Copy, Clone)]
pub struct StderrLogger;

impl VlcLoggerOps for StderrLogger {
    fn log(&mut self, _log_type: VlcLogType, _module: &str, message: &str) {
        eprintln!("{message}");
    }
}

/// Helper function mirroring `LoggerLog` in `src/clock/test/input_clock.c`.
pub fn logger_log(
    logger: &mut dyn VlcLoggerOps,
    log_type: VlcLogType,
    module: &str,
    message: &str,
) {
    logger.log(log_type, module, message);
}

/// Pair of system and stream timestamps (`clock_point_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

impl ClockPoint {
    pub const fn new(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }

    pub const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }
}

/// Long-term moving average filter (`average_t` from `clock_internal.h`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MovingAverage {
    pub value: f64,
    pub count: i32,
    pub range: i32,
}

impl MovingAverage {
    pub const fn new(range: i32) -> Self {
        Self {
            value: 0.0,
            count: 0,
            range: if range < 1 { 1 } else { range },
        }
    }

    pub fn reset(&mut self) {
        self.value = 0.0;
        self.count = 0;
    }

    pub fn reset_and_fill(&mut self, value: f64) {
        self.value = value;
        self.count = self.range;
    }

    pub fn update(&mut self, value: f64) {
        let denom = (self.count.min(self.range) + 1) as f64;
        self.value = (self.value * self.count.min(self.range) as f64 + value) / denom;
        if self.count < self.range {
            self.count += 1;
        }
    }

    pub const fn get(&self) -> f64 {
        self.value
    }

    pub fn rescale(&mut self, range: i32) {
        let new_range = range.max(1);
        if self.count > new_range {
            self.count = new_range;
        }
        self.range = new_range;
    }
}

/// Callbacks for the owner of a main output clock (`struct vlc_clock_cbs`).
pub trait VlcClockCbs {
    fn on_update(
        &mut self,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    );
}

/// Callbacks for an `InputClock` listener (`struct vlc_input_clock_cbs`).
pub trait VlcInputClockCbs {
    fn update(
        &mut self,
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    ) -> VlcTick;

    fn reset(&mut self);
}

impl<T: VlcInputClockCbs> VlcInputClockCbs for Rc<RefCell<T>> {
    fn update(
        &mut self,
        ck_system: VlcTick,
        ck_stream: VlcTick,
        rate: f64,
        discontinuity: bool,
    ) -> VlcTick {
        self.borrow_mut()
            .update(ck_system, ck_stream, rate, discontinuity)
    }

    fn reset(&mut self) {
        self.borrow_mut().reset();
    }
}

/// Snapshot of input clock state returned by `InputClock::get_state`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputClockState {
    pub stream_start: VlcTick,
    pub system_start: VlcTick,
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

/// Buffering duration pair returned by `InputClock::get_buffering_duration`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BufferingDuration {
    pub stream_duration: VlcTick,
    pub system_duration: VlcTick,
}

/// Input clock synchronization and buffering state (`input_clock_t`).
pub struct InputClock {
    logger: Box<dyn VlcLoggerOps>,
    listener: Option<Box<dyn VlcInputClockCbs>>,
    last: ClockPoint,
    buffering_duration: VlcTick,
    next_drift_update: VlcTick,
    drift: MovingAverage,
    late_values: [VlcTick; INPUT_CLOCK_LATE_COUNT],
    late_index: usize,
    ref_point: ClockPoint,
    has_reference: bool,
    origin_changed: bool,
    paused: bool,
    rate: f32,
    pts_delay: VlcTick,
    pause_date: VlcTick,
}

impl InputClock {
    /// Creates a new `InputClock` (`input_clock_New`).
    pub fn new(logger: Box<dyn VlcLoggerOps>, rate: f32) -> Self {
        Self {
            logger,
            listener: None,
            last: ClockPoint::invalid(),
            buffering_duration: 0,
            next_drift_update: VLC_TICK_INVALID,
            drift: MovingAverage::new(10),
            late_values: [0; INPUT_CLOCK_LATE_COUNT],
            late_index: 0,
            ref_point: ClockPoint::invalid(),
            has_reference: false,
            origin_changed: false,
            paused: false,
            rate,
            pts_delay: 0,
            pause_date: VLC_TICK_INVALID,
        }
    }

    /// Attaches a single listener before the first clock update (`input_clock_AttachListener`).
    pub fn attach_listener(&mut self, listener: Box<dyn VlcInputClockCbs>) {
        assert!(
            self.listener.is_none(),
            "input_clock listener already attached"
        );
        assert!(
            !self.has_reference,
            "input_clock listener must be attached before the first update"
        );
        self.listener = Some(listener);
    }

    /// Updates the clock with a new `(stream, system)` reference point (`input_clock_Update`).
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
        let can_pace_control = can_pace_control || buffering;

        assert!(
            ck_stream != VLC_TICK_INVALID && ck_system != VLC_TICK_INVALID,
            "invalid clock tick passed to input_clock_Update"
        );

        if !self.has_reference {
            reset_reference = true;
        } else if !buffering && self.last.stream != VLC_TICK_INVALID {
            assert!(self.last.system != VLC_TICK_INVALID);

            let stream_diff = ck_stream - self.last.stream;
            let system_diff = ((ck_system - self.last.system) as f64 * self.rate as f64) as VlcTick;
            let diff = stream_diff - system_diff;

            if (!self.origin_changed && diff > CR_MAX_GAP) || stream_diff < 0 {
                let msg1 = format!(
                    "clock gap, unexpected stream discontinuity: system_diff: {system_diff} stream_diff: {stream_diff}"
                );
                self.logger.log(VlcLogType::Warn, VLC_MODULE_NAME, &msg1);
                self.logger.log(
                    VlcLogType::Warn,
                    VLC_MODULE_NAME,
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
            self.has_reference = true;
            self.ref_point = ClockPoint::new(ck_system, ck_stream);
        }

        if !can_pace_control && self.next_drift_update < ck_system {
            let converted = self.clock_system_to_stream(ck_system);
            self.drift.update((converted - ck_stream) as f64);
            self.next_drift_update = ck_system + vlc_tick_from_ms(200);
        }

        if !can_pace_control || reset_reference {
            self.buffering_duration = 0;
        } else if extra_buffering_allowed {
            let duration = (ck_stream - self.last.stream).max(0);
            self.buffering_duration = (self.buffering_duration
                + (duration * CR_BUFFERING_RATE + 255) / 256)
                .min(CR_BUFFERING_TARGET);
        }

        self.last = ClockPoint::new(ck_system, ck_stream);

        let system_expected = self.clock_stream_to_system(ck_stream + self.drift.get() as VlcTick);
        let late = (ck_system - self.pts_delay) - system_expected;
        if late > 0 {
            self.late_values[self.late_index] = late;
            self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        self.update_listener(discontinuity);

        late
    }

    /// Resets the clock reference and drift (`input_clock_Reset`).
    pub fn reset(&mut self) {
        self.has_reference = false;
        self.origin_changed = false;
        self.ref_point = ClockPoint::invalid();
        self.last = ClockPoint::invalid();

        if let Some(listener) = self.listener.as_mut() {
            listener.reset();
        }
    }

    /// Changes playback rate (`input_clock_ChangeRate`).
    pub fn change_rate(&mut self, rate: f32) {
        let old_rate = self.rate;
        self.rate = rate;

        if self.has_reference {
            self.ref_point.system = self.last.system
                - (((self.last.system - self.ref_point.system) as f64 / rate as f64)
                    * old_rate as f64) as VlcTick;
            self.update_listener(false);
        }
    }

    /// Changes pause state (`input_clock_ChangePause`).
    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        assert!(self.paused != paused, "redundant pause state transition");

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

    /// Rebases the system origin (`input_clock_ChangeSystemOrigin`).
    pub fn change_system_origin(&mut self, system: VlcTick) {
        assert!(
            self.has_reference,
            "reference point required before changing system origin"
        );
        self.origin_changed = true;
        let offset = system - self.ref_point.system - self.clock_get_ts_offset();
        self.ref_point.system += offset;
        self.last.system += offset;
        self.update_listener(false);
    }

    /// Returns a wakeup deadline in system time (`input_clock_GetWakeup`).
    pub fn get_wakeup(&self) -> VlcTick {
        if self.has_reference {
            self.clock_stream_to_system(
                self.last.stream + self.drift.get() as VlcTick - self.buffering_duration,
            )
        } else {
            0
        }
    }

    /// Returns the current playback rate (`input_clock_GetRate`).
    pub const fn get_rate(&self) -> f32 {
        self.rate
    }

    /// Returns the current clock start/duration state (`input_clock_GetState`).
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

    /// Returns stream and system buffering durations (`input_clock_GetBufferingDuration`).
    pub fn get_buffering_duration(&self) -> VlcResult<BufferingDuration> {
        if !self.has_reference {
            return Err(VlcError::Generic("no reference point".to_string()));
        }
        Ok(BufferingDuration {
            stream_duration: self.last.stream - self.ref_point.stream,
            system_duration: self.last.system - self.ref_point.system,
        })
    }

    /// Returns elapsed system buffering duration up to `system_reference` (`input_clock_GetSystemDuration`).
    pub const fn get_system_duration(&self, system_reference: VlcTick) -> VlcTick {
        if !self.has_reference {
            return 0;
        }
        system_reference - self.ref_point.system
    }

    /// Configures minimum pts delay and drift averaging window (`input_clock_SetJitter`).
    pub fn set_jitter(&mut self, pts_delay: VlcTick, cr_average: i32) {
        let delay_delta = pts_delay - self.pts_delay;
        let mut late_shifted = [0; INPUT_CLOCK_LATE_COUNT];
        for (i, slot) in late_shifted.iter_mut().enumerate() {
            let idx = (self.late_index + 1 + i) % INPUT_CLOCK_LATE_COUNT;
            *slot = (self.late_values[idx] - delay_delta).max(0);
        }

        self.late_values = [0; INPUT_CLOCK_LATE_COUNT];
        self.late_index = 0;

        for &val in &late_shifted {
            if val <= 0 {
                continue;
            }
            self.late_values[self.late_index] = val;
            self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        if self.pts_delay < pts_delay {
            self.pts_delay = pts_delay;
        }

        let cr_average = cr_average.max(10);
        if self.drift.range != cr_average {
            self.drift.rescale(cr_average);
        }
    }

    /// Estimates pts delay needed to absorb jitter (`input_clock_GetJitter`).
    pub fn get_jitter(&self) -> VlcTick {
        let p = &self.late_values;
        let min_val = p[0].min(p[1]).min(p[2]);
        let max_val = p[0].max(p[1]).max(p[2]);
        let late_median = p[0] + p[1] + p[2] - min_val - max_val;
        self.pts_delay + late_median
    }

    fn clock_stream_to_system(&self, stream: VlcTick) -> VlcTick {
        if !self.has_reference {
            return VLC_TICK_INVALID;
        }
        (((stream - self.ref_point.stream) as f64) / self.rate as f64) as VlcTick
            + self.ref_point.system
    }

    fn clock_system_to_stream(&self, system: VlcTick) -> VlcTick {
        assert!(self.has_reference);
        (((system - self.ref_point.system) as f64) * self.rate as f64) as VlcTick
            + self.ref_point.stream
    }

    fn clock_get_ts_offset(&self) -> VlcTick {
        (self.pts_delay as f64 * (1.0 / self.rate as f64 - 1.0)) as VlcTick
    }

    fn update_listener(&mut self, discontinuity: bool) {
        let system_expected = self
            .clock_stream_to_system(self.last.stream + self.drift.get() as VlcTick)
            + self.pts_delay
            + self.clock_get_ts_offset();
        let stream = self.last.stream;
        let rate = self.rate as f64;

        if let Some(listener) = self.listener.as_mut() {
            let _ = listener.update(system_expected, stream, rate, discontinuity);
        }
    }
}

/// Abort-on-update clock listener (`clock_abort_ops` / `clock_update_abort`).
#[derive(Debug, Default, Copy, Clone)]
pub struct ClockAbortOps;

impl VlcClockCbs for ClockAbortOps {
    fn on_update(
        &mut self,
        _system_ts: VlcTick,
        _ts: VlcTick,
        _rate: f64,
        _frame_rate: u32,
        _frame_rate_base: u32,
    ) {
        panic!("No clock update should happen");
    }
}

/// Expected clock point used by `ClockValidate` (`struct clock_validate::expected`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ExpectedClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

/// Validating clock listener (`struct clock_validate` / `clock_validate_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ClockValidate {
    pub validate: bool,
    pub expected: ExpectedClockPoint,
}

impl ClockValidate {
    pub const fn new(expected_system: VlcTick, expected_stream: VlcTick) -> Self {
        Self {
            validate: false,
            expected: ExpectedClockPoint {
                system: expected_system,
                stream: expected_stream,
            },
        }
    }
}

impl VlcClockCbs for ClockValidate {
    fn on_update(
        &mut self,
        system_ts: VlcTick,
        ts: VlcTick,
        _rate: f64,
        _frame_rate: u32,
        _frame_rate_base: u32,
    ) {
        eprintln!(
            "clock_update_validate: system={system_ts} stream={ts}, checking against system={} stream={}",
            self.expected.system, self.expected.stream
        );
        self.validate = true;
        assert_eq!(self.expected.system, system_ts);
        assert_eq!(self.expected.stream, ts);
    }
}

/// Forwarding clock listener wrapper (`struct clock_listener_switch` / `clock_switch_ops`).
pub struct ClockListenerSwitch<'a> {
    pub cbs: &'a mut dyn VlcClockCbs,
}

impl<'a> ClockListenerSwitch<'a> {
    pub fn new(cbs: &'a mut dyn VlcClockCbs) -> Self {
        Self { cbs }
    }
}

impl VlcClockCbs for ClockListenerSwitch<'_> {
    fn on_update(
        &mut self,
        system_ts: VlcTick,
        ts: VlcTick,
        rate: f64,
        frame_rate: u32,
        frame_rate_base: u32,
    ) {
        self.cbs
            .on_update(system_ts, ts, rate, frame_rate, frame_rate_base);
    }
}

/// Direct port of `test_clock_update` from `src/clock/test/input_clock.c`.
pub fn test_clock_update() {
    let mut clock = InputClock::new(Box::new(StderrLogger), 1.0);

    {
        let system_now = VLC_TICK_0;
        let system_duration = clock.get_system_duration(system_now);
        assert_eq!(system_duration, 0);
    }

    let can_pace_control = true;
    let buffering_allowed = true;
    let date_stream = VLC_TICK_0;
    let date_system = VLC_TICK_0;
    clock.update(
        can_pace_control,
        buffering_allowed,
        false,
        date_stream,
        date_system,
    );

    let BufferingDuration {
        stream_duration,
        system_duration,
    } = clock
        .get_buffering_duration()
        .expect("clock must have a reference after update");
    eprintln!("system_duration={system_duration} stream_duration={stream_duration}");
    assert_eq!(stream_duration, 0);
    assert_eq!(system_duration, 0);

    let system_now = VLC_TICK_0;
    let system_duration = clock.get_system_duration(system_now);
    assert_eq!(system_duration, 0);

    // Reset drift
    clock.reset();
}

/// Direct port of `main` from `src/clock/test/input_clock.c`.
pub fn run_tests() {
    eprintln!("test_clock_update:");
    test_clock_update();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingListener {
        updates: Vec<(VlcTick, VlcTick, f64, bool)>,
        resets: usize,
    }

    impl VlcInputClockCbs for RecordingListener {
        fn update(
            &mut self,
            ck_system: VlcTick,
            ck_stream: VlcTick,
            rate: f64,
            discontinuity: bool,
        ) -> VlcTick {
            self.updates.push((ck_system, ck_stream, rate, discontinuity));
            0
        }

        fn reset(&mut self) {
            self.resets += 1;
        }
    }

    #[test]
    fn upstream_test_clock_update_passes() {
        assert_eq!(VLC_MODULE_NAME, "test_input_clock");
        run_tests();
    }

    #[test]
    fn buffering_duration_state_and_wakeup_progress() {
        let mut clock = InputClock::new(Box::new(StderrLogger), 1.0);
        assert!(clock.get_buffering_duration().is_err());
        assert!(clock.get_state().is_err());
        assert_eq!(clock.get_wakeup(), 0);

        let t0 = VLC_TICK_0;
        let t1 = t0 + vlc_tick_from_ms(80);
        let s1 = t0 + vlc_tick_from_ms(50);

        clock.update(true, false, true, t0, t0);
        clock.update(true, false, true, t1, s1);

        let dur = clock.get_buffering_duration().expect("valid reference");
        assert_eq!(dur.stream_duration, vlc_tick_from_ms(80));
        assert_eq!(dur.system_duration, vlc_tick_from_ms(50));
        assert_eq!(
            clock.get_system_duration(t0 + vlc_tick_from_ms(120)),
            vlc_tick_from_ms(120)
        );

        let state = clock.get_state().expect("valid state");
        assert_eq!(state.stream_start, t0);
        assert_eq!(state.system_start, t0);

        let expected_extra = (vlc_tick_from_ms(80) * CR_BUFFERING_RATE + 255) / 256;
        assert_eq!(clock.get_wakeup(), t1 - expected_extra);

        clock.change_rate(2.0);
        assert_eq!(clock.get_rate(), 2.0);
        clock.change_pause(true, s1);
        clock.change_pause(false, s1 + vlc_tick_from_ms(20));
        assert_eq!(
            clock.get_system_duration(s1 + vlc_tick_from_ms(20)),
            vlc_tick_from_ms(25)
        );
    }

    #[test]
    fn discontinuity_resets_reference_and_notifies_listener() {
        let listener = Rc::new(RefCell::new(RecordingListener::default()));
        let mut clock = InputClock::new(Box::new(StderrLogger), 1.0);
        clock.attach_listener(Box::new(Rc::clone(&listener)));

        let t0 = VLC_TICK_0;
        clock.update(true, false, false, t0, t0);
        clock.update(
            true,
            false,
            false,
            t0 + vlc_tick_from_ms(500),
            t0 + vlc_tick_from_ms(50),
        );
        clock.reset();

        let recorded = listener.borrow();
        assert_eq!(recorded.updates.len(), 2);
        assert!(!recorded.updates[0].3);
        assert!(recorded.updates[1].3);
        assert_eq!(recorded.resets, 1);
    }

    #[test]
    fn clock_validate_and_listener_switch_forward_updates() {
        let mut validator = ClockValidate::new(VLC_TICK_0 + 10_000, VLC_TICK_0 + 5_000);
        {
            let mut switcher = ClockListenerSwitch::new(&mut validator);
            switcher.on_update(VLC_TICK_0 + 10_000, VLC_TICK_0 + 5_000, 1.0, 24_000, 1_001);
        }
        assert!(validator.validate);
    }

    #[test]
    #[should_panic(expected = "No clock update should happen")]
    fn clock_abort_ops_panics_on_update() {
        let mut abort_ops = ClockAbortOps;
        let mut switcher = ClockListenerSwitch::new(&mut abort_ops);
        switcher.on_update(VLC_TICK_0, VLC_TICK_0, 1.0, 0, 1);
    }
}
