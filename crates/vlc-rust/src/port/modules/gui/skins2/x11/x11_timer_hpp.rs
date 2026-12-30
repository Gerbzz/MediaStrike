//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_timer.hpp`
//! (with behavioral contracts from `modules/gui/skins2/x11/x11_timer.cpp` and
//! `modules/gui/skins2/src/os_timer.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/x11/x11_timer.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum representable VLC tick value (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Default idle poll/sleep duration (in milliseconds) when no timers are scheduled.
pub const DEFAULT_IDLE_WAIT_MS: i32 = 1_000;

static MONOTONIC_ORIGIN: OnceLock<Instant> = OnceLock::new();
static NEXT_TIMER_ID: AtomicU64 = AtomicU64::new(1);

/// Returns a monotonic VLC tick timestamp (`vlc_tick_now()`), starting from `VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    let origin = MONOTONIC_ORIGIN.get_or_init(Instant::now);
    let elapsed_us = origin.elapsed().as_micros();
    let clamped = elapsed_us.min((i64::MAX - VLC_TICK_0) as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Unique identifier assigned to each `X11Timer` instance.
pub type TimerId = u64;

/// Command callback interface mirroring VLC skins2 `CmdGeneric`.
pub trait CmdGeneric {
    /// Executes the command associated with a timer firing.
    fn execute(&mut self);
}

impl<F: FnMut()> CmdGeneric for F {
    fn execute(&mut self) {
        self();
    }
}

/// OS-abstracted timer interface mirroring `OSTimer` (`src/os_timer.hpp`).
pub trait OsTimer {
    /// (Re)starts the timer with the given delay in milliseconds.
    /// If `one_shot` is `true`, stops the timer after the first callback execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stops the timer and removes it from its timer loop.
    fn stop(&mut self);
}

/// Pluggable wait backend for `X11TimerLoop::sleep`, mirroring the X11 `poll()` wait.
pub trait X11EventWaiter {
    /// Waits up to `delay_ms` milliseconds for an X11 event on `connection_number`.
    /// Returns `true` if the sleep was interrupted by an event, or `false` on timeout.
    fn wait(&mut self, connection_number: i32, delay_ms: i32) -> bool;
}

/// Default pure-Rust sleeper using `std::thread::sleep`.
#[derive(Debug, Default, Copy, Clone)]
pub struct StdSleepWaiter;

impl X11EventWaiter for StdSleepWaiter {
    fn wait(&mut self, _connection_number: i32, delay_ms: i32) -> bool {
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms as u64));
        }
        false
    }
}

struct TimerState {
    id: TimerId,
    command: Rc<RefCell<dyn CmdGeneric>>,
    interval: VlcTick,
    next_date: VlcTick,
    one_shot: bool,
    active: bool,
    generation: u64,
}

impl TimerState {
    fn new(command: Rc<RefCell<dyn CmdGeneric>>) -> Self {
        Self {
            id: NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed),
            command,
            interval: 0,
            next_date: VLC_TICK_INVALID,
            one_shot: false,
            active: false,
            generation: 0,
        }
    }

    fn execute(&mut self) -> (bool, Rc<RefCell<dyn CmdGeneric>>, u64) {
        self.next_date = self.next_date.saturating_add(self.interval);
        let keep_repeating = !self.one_shot;
        let cmd = Rc::clone(&self.command);
        let generation = self.generation;
        (keep_repeating, cmd, generation)
    }
}

struct TimerLoopInner {
    connection_number: i32,
    timers: Vec<Rc<RefCell<TimerState>>>,
    waiter: Box<dyn X11EventWaiter>,
}

/// X11-specific timer mirroring `X11Timer`.
///
/// Automatically stops and unregisters itself from its `X11TimerLoop` on drop.
pub struct X11Timer {
    state: Rc<RefCell<TimerState>>,
    timer_loop: Option<Rc<RefCell<TimerLoopInner>>>,
}

impl X11Timer {
    /// Creates a new `X11Timer` bound to `timer_loop` and executing `command`.
    pub fn new<C: CmdGeneric + 'static>(command: C, timer_loop: &X11TimerLoop) -> Self {
        Self {
            state: Rc::new(RefCell::new(TimerState::new(Rc::new(RefCell::new(command))))),
            timer_loop: Some(Rc::clone(&timer_loop.inner)),
        }
    }

    /// Creates a boxed-command `X11Timer` bound to `timer_loop`.
    pub fn from_shared_command(
        command: Rc<RefCell<dyn CmdGeneric>>,
        timer_loop: Option<&X11TimerLoop>,
    ) -> Self {
        Self {
            state: Rc::new(RefCell::new(TimerState::new(command))),
            timer_loop: timer_loop.map(|tl| Rc::clone(&tl.inner)),
        }
    }

    /// Creates a standalone `X11Timer` not yet attached to an `X11TimerLoop`.
    pub fn standalone<C: CmdGeneric + 'static>(command: C) -> Self {
        Self {
            state: Rc::new(RefCell::new(TimerState::new(Rc::new(RefCell::new(command))))),
            timer_loop: None,
        }
    }

    /// Returns the timer's unique identifier.
    pub fn id(&self) -> TimerId {
        self.state.borrow().id
    }

    /// (Re)starts the timer relative to an explicit `now` tick timestamp.
    pub fn start_at(&mut self, delay_ms: i32, one_shot: bool, now: VlcTick) {
        let interval = vlc_tick_from_ms(i64::from(delay_ms.max(0)));
        {
            let mut st = self.state.borrow_mut();
            st.interval = interval;
            st.one_shot = one_shot;
            st.next_date = now.saturating_add(interval);
            st.active = true;
            st.generation = st.generation.wrapping_add(1);
        }

        if let Some(loop_inner) = &self.timer_loop {
            let mut inner = loop_inner.borrow_mut();
            let id = self.state.borrow().id;
            if !inner.timers.iter().any(|t| t.borrow().id == id) {
                inner.timers.push(Rc::clone(&self.state));
            }
        }
    }

    /// (Re)starts the timer with `delay_ms` milliseconds using `vlc_tick_now()`.
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.start_at(delay_ms, one_shot, vlc_tick_now());
    }

    /// Stops the timer and removes it from its `X11TimerLoop`.
    pub fn stop(&mut self) {
        let id = {
            let mut st = self.state.borrow_mut();
            st.active = false;
            st.generation = st.generation.wrapping_add(1);
            st.id
        };

        if let Some(loop_inner) = &self.timer_loop {
            let mut inner = loop_inner.borrow_mut();
            inner.timers.retain(|t| t.borrow().id != id);
        }
    }

    /// Returns the next scheduled execution tick (`getNextDate()`).
    pub fn get_next_date(&self) -> VlcTick {
        self.state.borrow().next_date
    }

    /// Returns the configured interval in VLC ticks.
    pub fn interval(&self) -> VlcTick {
        self.state.borrow().interval
    }

    /// Returns `true` if the timer is configured as one-shot.
    pub fn is_one_shot(&self) -> bool {
        self.state.borrow().one_shot
    }

    /// Returns `true` if the timer is currently active.
    pub fn is_active(&self) -> bool {
        self.state.borrow().active
    }

    /// Executes the callback and advances `next_date` by `interval`.
    /// Returns `false` if the timer is one-shot and must be removed afterwards.
    pub fn execute(&mut self) -> bool {
        let (keep_repeating, cmd, _generation) = self.state.borrow_mut().execute();
        cmd.borrow_mut().execute();
        keep_repeating
    }
}

impl OsTimer for X11Timer {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        X11Timer::start(self, delay_ms, one_shot);
    }

    fn stop(&mut self) {
        X11Timer::stop(self);
    }
}

impl Drop for X11Timer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Manages and dispatches a set of `X11Timer` instances, mirroring `X11TimerLoop`.
#[derive(Clone)]
pub struct X11TimerLoop {
    inner: Rc<RefCell<TimerLoopInner>>,
}

impl X11TimerLoop {
    /// Creates a timer loop associated with the X11 display `connection_number`.
    pub fn new(connection_number: i32) -> Self {
        Self::with_waiter(connection_number, Box::new(StdSleepWaiter))
    }

    /// Creates a timer loop with a custom `X11EventWaiter` backend.
    pub fn with_waiter(connection_number: i32, waiter: Box<dyn X11EventWaiter>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(TimerLoopInner {
                connection_number,
                timers: Vec::new(),
                waiter,
            })),
        }
    }

    /// Returns the X11 display connection number.
    pub fn connection_number(&self) -> i32 {
        self.inner.borrow().connection_number
    }

    /// Returns the number of currently registered timers.
    pub fn timer_count(&self) -> usize {
        self.inner.borrow().timers.len()
    }

    /// Adds a timer to the manager (`addTimer`).
    pub fn add_timer(&mut self, timer: &X11Timer) {
        let id = timer.id();
        let mut inner = self.inner.borrow_mut();
        if !inner.timers.iter().any(|t| t.borrow().id == id) {
            inner.timers.push(Rc::clone(&timer.state));
        }
    }

    /// Removes a timer from the manager (`removeTimer`).
    pub fn remove_timer(&mut self, timer: &X11Timer) {
        let id = timer.id();
        let mut inner = self.inner.borrow_mut();
        inner.timers.retain(|t| t.borrow().id != id);
    }

    /// Waits for the next due timer using `vlc_tick_now()` and executes it.
    pub fn wait_next_timer(&mut self) {
        self.wait_next_timer_at(vlc_tick_now());
    }

    /// Waits for and executes the next due timer relative to an explicit `cur_date`.
    pub fn wait_next_timer_at(&mut self, cur_date: VlcTick) {
        let next_candidate = {
            let inner = self.inner.borrow();
            let mut best_date = VLC_TICK_MAX;
            let mut best_timer: Option<Rc<RefCell<TimerState>>> = None;

            for timer in &inner.timers {
                let timer_date = timer.borrow().next_date;
                if timer_date < best_date {
                    best_date = timer_date;
                    best_timer = Some(Rc::clone(timer));
                }
            }
            best_timer.map(|t| (t, best_date))
        };

        let Some((next_timer, next_date)) = next_candidate else {
            let _ = self.sleep(DEFAULT_IDLE_WAIT_MS);
            return;
        };

        if next_date > cur_date {
            let remaining_ms =
                ms_from_vlc_tick(next_date.saturating_sub(cur_date)).clamp(0, i64::from(i32::MAX));
            if self.sleep(remaining_ms as i32) {
                // Sleep was interrupted by an X11 event: stop here.
                return;
            }
        }

        let (keep_repeating, cmd, gen_before) = next_timer.borrow_mut().execute();
        cmd.borrow_mut().execute();

        if !keep_repeating {
            let should_remove = {
                let mut st = next_timer.borrow_mut();
                if st.generation == gen_before {
                    st.active = false;
                    true
                } else {
                    false
                }
            };

            if should_remove {
                let id = next_timer.borrow().id;
                self.inner
                    .borrow_mut()
                    .timers
                    .retain(|t| t.borrow().id != id);
            }
        }
    }

    /// Sleeps for `delay_ms` milliseconds unless an X11 event interrupts the wait.
    /// Returns `true` if interrupted by an X11 event.
    fn sleep(&mut self, delay_ms: i32) -> bool {
        let mut inner = self.inner.borrow_mut();
        let conn = inner.connection_number;
        inner.waiter.wait(conn, delay_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Clone)]
    struct MockWaiter {
        interrupt: bool,
        last_call: Rc<RefCell<Option<(i32, i32)>>>,
    }

    impl MockWaiter {
        fn new(interrupt: bool) -> (Self, Rc<RefCell<Option<(i32, i32)>>>) {
            let last_call = Rc::new(RefCell::new(None));
            (
                Self {
                    interrupt,
                    last_call: Rc::clone(&last_call),
                },
                last_call,
            )
        }
    }

    impl X11EventWaiter for MockWaiter {
        fn wait(&mut self, connection_number: i32, delay_ms: i32) -> bool {
            *self.last_call.borrow_mut() = Some((connection_number, delay_ms));
            self.interrupt
        }
    }

    #[test]
    fn one_shot_timer_executes_once_and_unregisters() {
        let (waiter, _) = MockWaiter::new(false);
        let mut timer_loop = X11TimerLoop::with_waiter(42, Box::new(waiter));
        let hits = Rc::new(Cell::new(0usize));
        let hits_clone = Rc::clone(&hits);

        let mut timer = X11Timer::new(
            move || {
                hits_clone.set(hits_clone.get() + 1);
            },
            &timer_loop,
        );

        let t0 = VLC_TICK_0 + 10_000;
        timer.start_at(25, true, t0);

        assert_eq!(timer.get_next_date(), t0 + vlc_tick_from_ms(25));
        assert!(timer.is_active());
        assert!(timer.is_one_shot());
        assert_eq!(timer_loop.timer_count(), 1);

        timer_loop.wait_next_timer_at(t0 + vlc_tick_from_ms(25));

        assert_eq!(hits.get(), 1);
        assert!(!timer.is_active());
        assert_eq!(timer_loop.timer_count(), 0);
    }

    #[test]
    fn periodic_timer_advances_next_date_and_stops_cleanly() {
        let (waiter, _) = MockWaiter::new(false);
        let mut timer_loop = X11TimerLoop::with_waiter(7, Box::new(waiter));
        let hits = Rc::new(Cell::new(0usize));
        let hits_clone = Rc::clone(&hits);

        let mut timer = X11Timer::new(
            move || {
                hits_clone.set(hits_clone.get() + 1);
            },
            &timer_loop,
        );

        let t0 = 1_000;
        timer.start_at(10, false, t0);
        assert_eq!(timer.get_next_date(), 11_000);

        timer_loop.wait_next_timer_at(11_000);
        assert_eq!(hits.get(), 1);
        assert_eq!(timer.get_next_date(), 21_000);
        assert_eq!(timer_loop.timer_count(), 1);

        timer_loop.wait_next_timer_at(21_000);
        assert_eq!(hits.get(), 2);
        assert_eq!(timer.get_next_date(), 31_000);

        timer.stop();
        assert!(!timer.is_active());
        assert_eq!(timer_loop.timer_count(), 0);
    }

    #[test]
    fn interrupted_sleep_does_not_execute_timer() {
        let (waiter, last_call) = MockWaiter::new(true);
        let mut timer_loop = X11TimerLoop::with_waiter(99, Box::new(waiter));
        let hits = Rc::new(Cell::new(0usize));
        let hits_clone = Rc::clone(&hits);

        let mut timer = X11Timer::new(
            move || {
                hits_clone.set(hits_clone.get() + 1);
            },
            &timer_loop,
        );

        let t0 = 5_000;
        timer.start_at(50, true, t0);
        timer_loop.wait_next_timer_at(t0);

        assert_eq!(*last_call.borrow(), Some((99, 50)));
        assert_eq!(hits.get(), 0);
        assert_eq!(timer_loop.timer_count(), 1);
    }

    #[test]
    fn earliest_timer_is_dispatched_first_and_drop_unregisters() {
        let (waiter, _) = MockWaiter::new(false);
        let mut timer_loop = X11TimerLoop::with_waiter(3, Box::new(waiter));
        let log = Rc::new(RefCell::new(Vec::new()));

        let log_a = Rc::clone(&log);
        let mut timer_slow = X11Timer::new(move || log_a.borrow_mut().push("slow"), &timer_loop);

        let log_b = Rc::clone(&log);
        let mut timer_fast = X11Timer::new(move || log_b.borrow_mut().push("fast"), &timer_loop);

        let t0 = 10_000;
        timer_slow.start_at(50, true, t0);
        timer_fast.start_at(15, true, t0);
        assert_eq!(timer_loop.timer_count(), 2);

        timer_loop.wait_next_timer_at(t0 + vlc_tick_from_ms(20));
        assert_eq!(*log.borrow(), vec!["fast"]);
        assert_eq!(timer_loop.timer_count(), 1);

        drop(timer_slow);
        drop(timer_fast);
        assert_eq!(timer_loop.timer_count(), 0);
    }
}
