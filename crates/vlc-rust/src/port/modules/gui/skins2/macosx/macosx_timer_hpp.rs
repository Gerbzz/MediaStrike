//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_timer.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/macosx/macosx_timer.hpp` (VideoLAN VLC)
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>
//! - License: GPL-2.0-or-later (and LGPL-2.1-or-later compatible VLC port module)
//!
//! Declares [`MacOSXTimer`], the macOS `NSTimer`-backed implementation of the
//! skins2 [`OSTimer`] interface that schedules one-shot or repeating execution of
//! a [`CmdGeneric`] callback.

use crate::prelude::*;

/// Minimum timer interval in milliseconds enforced by `MacOSXTimer::start`
/// (`std::max(delay, 1)` in upstream `macosx_timer.mm`).
pub const MIN_TIMER_DELAY_MS: i32 = 1;

/// Opaque handle representing VLC's `intf_thread_t *` interface context passed
/// to skins2 `OSTimer` / `MacOSXTimer` constructors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IntfThreadRef {
    pub id: usize,
}

impl IntfThreadRef {
    /// Creates an interface context handle from a numeric identifier.
    pub const fn new(id: usize) -> Self {
        Self { id }
    }

    /// Returns a null/unassigned interface handle.
    pub const fn null() -> Self {
        Self { id: 0 }
    }
}

/// Abstract command callback invoked when a skins2 timer fires
/// (`CmdGeneric` in `modules/gui/skins2/commands/cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command action.
    fn execute(&mut self);
}

impl<C: CmdGeneric + ?Sized> CmdGeneric for Box<C> {
    fn execute(&mut self) {
        (**self).execute();
    }
}

/// Adapter wrapping any `FnMut()` closure as a [`CmdGeneric`] implementation.
#[derive(Debug, Clone)]
pub struct FnCmd<F>(pub F);

impl<F: FnMut()> CmdGeneric for FnCmd<F> {
    fn execute(&mut self) {
        (self.0)();
    }
}

/// Base interface for OS-specific skins2 timers (`OSTimer` in
/// `modules/gui/skins2/src/os_timer.hpp`).
pub trait OSTimer {
    /// (Re)start the timer with the given delay (in milliseconds).
    ///
    /// If `one_shot` is `true`, stop the timer after the first execution of
    /// the callback.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop and invalidate the timer.
    fn stop(&mut self);
}

/// Pure-Rust model of Apple Foundation's `NSTimer` scheduled on
/// `[NSRunLoop mainRunLoop]` (`@class NSTimer` forward-declared in
/// `macosx_timer.hpp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsTimer {
    interval_ms: i32,
    interval_ticks: VlcTick,
    repeats: bool,
    valid: bool,
    start_tick: VlcTick,
    next_fire_tick: VlcTick,
    fire_count: u64,
}

impl NsTimer {
    /// Creates a timer configured with `interval_secs` and `repeats`,
    /// mirroring `[NSTimer timerWithTimeInterval:repeats:block:]`.
    pub fn timer_with_time_interval(interval_secs: f64, repeats: bool) -> VlcResult<Self> {
        if !interval_secs.is_finite() {
            return Err(VlcError::InvalidArg(
                "timer interval must be a finite number of seconds".to_string(),
            ));
        }
        let ms = (interval_secs * 1000.0).round();
        let clamped_ms = if ms < MIN_TIMER_DELAY_MS as f64 {
            MIN_TIMER_DELAY_MS
        } else if ms > i32::MAX as f64 {
            i32::MAX
        } else {
            ms as i32
        };
        Ok(Self::from_delay_ms(clamped_ms, repeats, VLC_TICK_0))
    }

    /// Creates an active timer from a millisecond delay (clamped to
    /// [`MIN_TIMER_DELAY_MS`]) anchored at `start_tick`.
    pub const fn from_delay_ms(delay_ms: i32, repeats: bool, start_tick: VlcTick) -> Self {
        let clamped_ms = if delay_ms < MIN_TIMER_DELAY_MS {
            MIN_TIMER_DELAY_MS
        } else {
            delay_ms
        };
        let interval_ticks = vlc_tick_from_ms(clamped_ms as i64);
        let anchor = if start_tick <= VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            start_tick
        };
        Self {
            interval_ms: clamped_ms,
            interval_ticks,
            repeats,
            valid: true,
            start_tick: anchor,
            next_fire_tick: anchor.saturating_add(interval_ticks),
            fire_count: 0,
        }
    }

    /// Invalidates the timer (`[m_pTimer invalidate]`).
    pub fn invalidate(&mut self) {
        self.valid = false;
    }

    /// Returns whether the timer is currently valid (not invalidated).
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns `true` if this timer repeats after each firing.
    pub const fn repeats(&self) -> bool {
        self.repeats
    }

    /// Returns the clamped interval in milliseconds.
    pub const fn interval_ms(&self) -> i32 {
        self.interval_ms
    }

    /// Returns the timer interval in VLC ticks (`vlc_tick_t`).
    pub const fn interval_ticks(&self) -> VlcTick {
        self.interval_ticks
    }

    /// Returns the timer interval in seconds (`timeInterval`).
    pub fn time_interval_secs(&self) -> f64 {
        self.interval_ms as f64 / 1000.0
    }

    /// Returns the tick at which the timer started.
    pub const fn start_tick(&self) -> VlcTick {
        self.start_tick
    }

    /// Returns the next scheduled fire tick.
    pub const fn next_fire_tick(&self) -> VlcTick {
        self.next_fire_tick
    }

    /// Returns how many times this timer has fired so far.
    pub const fn fire_count(&self) -> u64 {
        self.fire_count
    }
}

/// macOS specific timer implementation (`MacOSXTimer` in
/// `modules/gui/skins2/macosx/macosx_timer.hpp`).
#[derive(Debug)]
pub struct MacOSXTimer<C: CmdGeneric> {
    intf: IntfThreadRef,
    m_r_command: C,
    m_p_timer: Option<NsTimer>,
}

impl<C: CmdGeneric> MacOSXTimer<C> {
    /// Constructs a new `MacOSXTimer` bound to `intf` and command `cmd`.
    ///
    /// Mirrors `MacOSXTimer::MacOSXTimer( intf_thread_t *pIntf, CmdGeneric &rCmd )`.
    pub fn new(intf: IntfThreadRef, cmd: C) -> Self {
        Self {
            intf,
            m_r_command: cmd,
            m_p_timer: None,
        }
    }

    /// (Re)start the timer with the given delay (in ms).
    ///
    /// If `one_shot` is `true`, stop the timer after the first execution of
    /// the callback. Delays below [`MIN_TIMER_DELAY_MS`] are clamped to `1` ms.
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.start_at(delay_ms, one_shot, VLC_TICK_0);
    }

    /// (Re)start the timer anchored at an explicit `now` [`VlcTick`].
    pub fn start_at(&mut self, delay_ms: i32, one_shot: bool, now: VlcTick) {
        self.stop();
        self.m_p_timer = Some(NsTimer::from_delay_ms(delay_ms, !one_shot, now));
    }

    /// Stop and invalidate the timer (`MacOSXTimer::stop()`).
    pub fn stop(&mut self) {
        if let Some(mut timer) = self.m_p_timer.take() {
            timer.invalidate();
        }
    }

    /// Polls the timer at timestamp `now` and executes the bound command if due.
    ///
    /// Returns `true` if the callback was executed. One-shot timers are
    /// invalidated and cleared before invoking `execute()`, while repeating
    /// timers advance their next fire deadline.
    pub fn fire_if_due(&mut self, now: VlcTick) -> bool {
        let is_due = match self.m_p_timer.as_ref() {
            Some(timer) => timer.is_valid() && now >= timer.next_fire_tick,
            None => false,
        };
        if !is_due {
            return false;
        }

        let is_one_shot = self.m_p_timer.as_ref().is_some_and(|t| !t.repeats);
        if is_one_shot {
            self.stop();
        } else if let Some(timer) = self.m_p_timer.as_mut() {
            timer.fire_count = timer.fire_count.saturating_add(1);
            let step = timer.interval_ticks.max(1);
            let elapsed = now.saturating_sub(timer.next_fire_tick);
            let periods = elapsed / step + 1;
            timer.next_fire_tick = timer
                .next_fire_tick
                .saturating_add(periods.saturating_mul(step));
        }

        self.m_r_command.execute();
        true
    }

    /// Immediately fires the active timer once if valid, applying one-shot or
    /// repeating state transitions and invoking the bound command.
    pub fn trigger_once(&mut self) -> bool {
        let Some(next_fire) = self
            .m_p_timer
            .as_ref()
            .filter(|t| t.is_valid())
            .map(|t| t.next_fire_tick)
        else {
            return false;
        };
        self.fire_if_due(next_fire)
    }

    /// Returns `true` when an active valid `NSTimer` is currently scheduled.
    pub fn is_active(&self) -> bool {
        self.m_p_timer.as_ref().is_some_and(NsTimer::is_valid)
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.intf
    }

    /// Returns a reference to the underlying [`NsTimer`] when scheduled.
    pub fn timer(&self) -> Option<&NsTimer> {
        self.m_p_timer.as_ref()
    }

    /// Returns a shared reference to the bound command.
    pub fn command(&self) -> &C {
        &self.m_r_command
    }

    /// Returns a mutable reference to the bound command.
    pub fn command_mut(&mut self) -> &mut C {
        &mut self.m_r_command
    }
}

impl<C: CmdGeneric> OSTimer for MacOSXTimer<C> {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        MacOSXTimer::start(self, delay_ms, one_shot);
    }

    fn stop(&mut self) {
        MacOSXTimer::stop(self);
    }
}

impl<C: CmdGeneric> Drop for MacOSXTimer<C> {
    /// Mirrors `MacOSXTimer::~MacOSXTimer()`, which calls `stop()`.
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct CounterCmd {
        hits: Rc<Cell<u32>>,
    }

    impl CmdGeneric for CounterCmd {
        fn execute(&mut self) {
            self.hits.set(self.hits.get() + 1);
        }
    }

    #[test]
    fn start_clamps_delay_and_sets_repeat_flag() {
        let hits = Rc::new(Cell::new(0));
        let mut timer = MacOSXTimer::new(IntfThreadRef::new(42), CounterCmd { hits });

        assert!(!timer.is_active());
        assert_eq!(timer.intf(), IntfThreadRef::new(42));

        timer.start(0, true);
        let ns = timer.timer().expect("timer should be scheduled");
        assert!(ns.is_valid());
        assert!(!ns.repeats());
        assert_eq!(ns.interval_ms(), MIN_TIMER_DELAY_MS);
        assert_eq!(ns.interval_ticks(), vlc_tick_from_ms(1));
        assert!((ns.time_interval_secs() - 0.001).abs() < f64::EPSILON);

        timer.start(-25, false);
        let ns = timer.timer().expect("timer should be rescheduled");
        assert_eq!(ns.interval_ms(), 1);
        assert!(ns.repeats());
    }

    #[test]
    fn oneshot_fires_once_and_stops_automatically() {
        let hits = Rc::new(Cell::new(0));
        let mut timer = MacOSXTimer::new(
            IntfThreadRef::null(),
            CounterCmd {
                hits: Rc::clone(&hits),
            },
        );

        timer.start_at(50, true, 10_000);
        assert!(!timer.fire_if_due(10_000 + vlc_tick_from_ms(49)));
        assert_eq!(hits.get(), 0);
        assert!(timer.is_active());

        assert!(timer.fire_if_due(10_000 + vlc_tick_from_ms(50)));
        assert_eq!(hits.get(), 1);
        assert!(!timer.is_active());
        assert!(timer.timer().is_none());

        assert!(!timer.fire_if_due(10_000 + vlc_tick_from_ms(200)));
        assert_eq!(hits.get(), 1);
    }

    #[test]
    fn repeating_timer_fires_periodically_until_stopped() {
        let hits = Rc::new(Cell::new(0));
        let mut timer = MacOSXTimer::new(
            IntfThreadRef::new(1),
            FnCmd(|| {
                hits.set(hits.get() + 1);
            }),
        );

        let os_timer: &mut dyn OSTimer = &mut timer;
        os_timer.start(20, false);

        assert!(timer.trigger_once());
        assert_eq!(hits.get(), 1);
        assert!(timer.is_active());
        assert_eq!(timer.timer().map(NsTimer::fire_count), Some(1));

        let next_due = timer.timer().unwrap().next_fire_tick();
        assert!(timer.fire_if_due(next_due));
        assert_eq!(hits.get(), 2);

        timer.stop();
        assert!(!timer.is_active());
        assert!(!timer.trigger_once());
        assert_eq!(hits.get(), 2);
    }

    #[test]
    fn ns_timer_rejects_non_finite_interval() {
        assert!(matches!(
            NsTimer::timer_with_time_interval(f64::NAN, false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            NsTimer::timer_with_time_interval(f64::INFINITY, true),
            Err(VlcError::InvalidArg(_))
        ));

        let valid = NsTimer::timer_with_time_interval(0.25, true).expect("finite interval");
        assert_eq!(valid.interval_ms(), 250);
        assert_eq!(ms_from_vlc_tick(valid.interval_ticks()), 250);
        assert!(valid.repeats());
    }
}
