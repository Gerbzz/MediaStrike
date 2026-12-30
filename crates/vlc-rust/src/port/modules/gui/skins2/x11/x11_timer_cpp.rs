//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/x11/x11_timer.cpp`
//! (and declarations from `modules/gui/skins2/x11/x11_timer.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/x11/x11_timer.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (VLC skins2 module; VLC project LGPL-2.1-or-later / GPL-2.0-or-later)

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Maximum tick sentinel matching VLC's `VLC_TICK_MAX`.
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Idle sleep duration (in milliseconds) when no timers are registered in `X11TimerLoop`.
pub const X11_IDLE_SLEEP_MS: i32 = 1000;

static TIMER_ID_SEQ: AtomicU64 = AtomicU64::new(1);
static CLOCK_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns the current monotonic VLC tick (`vlc_tick_now()`), guaranteed `>= VLC_TICK_0`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = CLOCK_EPOCH.get_or_init(Instant::now);
    let elapsed_us = epoch.elapsed().as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX - VLC_TICK_0);
    VLC_TICK_0.saturating_add(ticks)
}

/// Base command trait mirroring skins2 `CmdGeneric`.
pub trait CmdGeneric {
    /// Executes the command action.
    fn execute(&mut self);

    /// Returns the command type identifier (defaults to empty string, matching C++ `CmdGeneric`).
    fn get_type(&self) -> &str {
        ""
    }
}

/// Closure-backed adapter implementing [`CmdGeneric`].
pub struct FnCommand<F>
where
    F: FnMut(),
{
    cmd_type: String,
    func: F,
}

impl<F> FnCommand<F>
where
    F: FnMut(),
{
    /// Creates a new closure-backed command with an optional type name.
    pub fn new(cmd_type: impl Into<String>, func: F) -> Self {
        Self {
            cmd_type: cmd_type.into(),
            func,
        }
    }
}

impl<F> CmdGeneric for FnCommand<F>
where
    F: FnMut(),
{
    fn execute(&mut self) {
        (self.func)();
    }

    fn get_type(&self) -> &str {
        &self.cmd_type
    }
}

/// Base timer interface mirroring skins2 `OSTimer`.
pub trait OsTimer {
    /// (Re)starts the timer with the given delay in milliseconds.
    /// If `one_shot` is `true`, the timer stops after the first callback execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stops the timer and unregisters it from its timer loop.
    fn stop(&mut self);
}

/// Monotonic tick source abstraction used by `X11Timer` and `X11TimerLoop`.
pub trait TimerClock {
    /// Returns the current tick in microseconds.
    fn now(&self) -> VlcTick;
}

/// Default system monotonic clock backed by `std::time::Instant`.
#[derive(Debug, Default, Copy, Clone)]
pub struct MonotonicClock;

impl TimerClock for MonotonicClock {
    fn now(&self) -> VlcTick {
        vlc_tick_now()
    }
}

/// Abstraction over X11 display file-descriptor polling (`poll(&ufd, 1, delay)`).
pub trait X11PollSource {
    /// Waits up to `timeout_ms` milliseconds for an X11 event on `connection_number`.
    /// Returns `true` if the sleep was interrupted by a readable event, `false` on timeout.
    fn poll_readable(&mut self, connection_number: i32, timeout_ms: i32) -> bool;
}

/// Pure-Rust timeout-only poll implementation (never reports an external X11 event).
#[derive(Debug, Default, Copy, Clone)]
pub struct SleepingPollSource;

impl X11PollSource for SleepingPollSource {
    fn poll_readable(&mut self, _connection_number: i32, timeout_ms: i32) -> bool {
        if timeout_ms > 0 {
            std::thread::sleep(Duration::from_millis(timeout_ms as u64));
        }
        false
    }
}

/// Channel-backed poll source that wakes early when a wakeup signal is sent.
pub struct ChannelPollSource {
    rx: mpsc::Receiver<()>,
}

impl ChannelPollSource {
    /// Creates a `(ChannelPollSource, Sender)` pair for interruptible waits.
    pub fn new() -> (Self, mpsc::Sender<()>) {
        let (tx, rx) = mpsc::channel();
        (Self { rx }, tx)
    }
}

impl X11PollSource for ChannelPollSource {
    fn poll_readable(&mut self, _connection_number: i32, timeout_ms: i32) -> bool {
        if timeout_ms < 0 {
            self.rx.recv().is_ok()
        } else if timeout_ms == 0 {
            self.rx.try_recv().is_ok()
        } else {
            self.rx
                .recv_timeout(Duration::from_millis(timeout_ms as u64))
                .is_ok()
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
struct TimerId(u64);

struct TimerState {
    id: TimerId,
    command: Rc<RefCell<dyn CmdGeneric>>,
    interval: VlcTick,
    next_date: VlcTick,
    one_shot: bool,
}

struct TimerLoopInner {
    connection_number: i32,
    timers: Vec<Rc<RefCell<TimerState>>>,
    clock: Rc<dyn TimerClock>,
    poller: RefCell<Box<dyn X11PollSource>>,
}

/// X11-specific timer loop managing a set of [`X11Timer`] instances.
///
/// Mirrors `X11TimerLoop` in `modules/gui/skins2/x11/x11_timer.cpp`.
#[derive(Clone)]
pub struct X11TimerLoop {
    inner: Rc<RefCell<TimerLoopInner>>,
}

impl X11TimerLoop {
    /// Creates a new timer loop for the given X11 display `connection_number`.
    pub fn new(connection_number: i32) -> Self {
        Self::with_backend(
            connection_number,
            Rc::new(MonotonicClock),
            Box::new(SleepingPollSource),
        )
    }

    /// Creates a timer loop with explicit clock and poll implementations.
    pub fn with_backend(
        connection_number: i32,
        clock: Rc<dyn TimerClock>,
        poller: Box<dyn X11PollSource>,
    ) -> Self {
        Self {
            inner: Rc::new(RefCell::new(TimerLoopInner {
                connection_number,
                timers: Vec::new(),
                clock,
                poller: RefCell::new(poller),
            })),
        }
    }

    /// Returns the X11 display connection file descriptor / number.
    pub fn connection_number(&self) -> i32 {
        self.inner.borrow().connection_number
    }

    /// Returns the number of currently registered timers.
    pub fn timer_count(&self) -> usize {
        self.inner.borrow().timers.len()
    }

    /// Returns the current tick from the loop's configured clock.
    pub fn now(&self) -> VlcTick {
        let clock = Rc::clone(&self.inner.borrow().clock);
        clock.now()
    }

    /// Registers `timer` in the manager (`X11TimerLoop::addTimer`).
    pub fn add_timer(&self, timer: &X11Timer) {
        let mut inner = self.inner.borrow_mut();
        let target_id = timer.id;
        if !inner.timers.iter().any(|t| t.borrow().id == target_id) {
            inner.timers.push(Rc::clone(&timer.state));
        }
    }

    /// Unregisters `timer` from the manager (`X11TimerLoop::removeTimer`).
    pub fn remove_timer(&self, timer: &X11Timer) {
        let mut inner = self.inner.borrow_mut();
        let target_id = timer.id;
        inner.timers.retain(|t| t.borrow().id != target_id);
    }

    /// Waits for the next timer due date (unless interrupted by an X11 event)
    /// and executes it (`X11TimerLoop::waitNextTimer`).
    pub fn wait_next_timer(&self) {
        let (cur_date, next_timer, next_date) = {
            let inner = self.inner.borrow();
            let cur_date = inner.clock.now();
            let mut next_date = VLC_TICK_MAX;
            let mut next_timer: Option<Rc<RefCell<TimerState>>> = None;

            for timer in &inner.timers {
                let timer_date = timer.borrow().next_date;
                if timer_date < next_date {
                    next_timer = Some(Rc::clone(timer));
                    next_date = timer_date;
                }
            }
            (cur_date, next_timer, next_date)
        };

        let Some(next_timer) = next_timer else {
            let _ = self.sleep(X11_IDLE_SLEEP_MS);
            return;
        };

        if next_date > cur_date {
            let delay_ms = ms_from_vlc_tick(next_date - cur_date).clamp(0, i32::MAX as i64) as i32;
            if self.sleep(delay_ms) {
                // The sleep has been interrupted: stop here.
                return;
            }
        }

        // Advance next_date and snapshot command outside any TimerLoopInner borrow
        // so callbacks may safely add or remove timers re-entrantly.
        let (cmd, keep, timer_id) = {
            let mut state = next_timer.borrow_mut();
            state.next_date = state.next_date.saturating_add(state.interval);
            (Rc::clone(&state.command), !state.one_shot, state.id)
        };

        cmd.borrow_mut().execute();

        if !keep {
            let mut inner = self.inner.borrow_mut();
            inner.timers.retain(|t| t.borrow().id != timer_id);
        }
    }

    /// Sleeps for `delay_ms` milliseconds unless an X11 event is received (`X11TimerLoop::sleep`).
    /// Returns `true` if the sleep was interrupted.
    pub fn sleep(&self, delay_ms: i32) -> bool {
        let inner = self.inner.borrow();
        let conn = inner.connection_number;
        let mut poller = inner.poller.borrow_mut();
        poller.poll_readable(conn, delay_ms)
    }
}

/// X11-specific timer registered with an [`X11TimerLoop`].
///
/// Mirrors `X11Timer` in `modules/gui/skins2/x11/x11_timer.cpp`.
pub struct X11Timer {
    id: TimerId,
    timer_loop: X11TimerLoop,
    state: Rc<RefCell<TimerState>>,
}

impl X11Timer {
    /// Creates a new `X11Timer` bound to `timer_loop` and `command`.
    pub fn new(timer_loop: X11TimerLoop, command: Rc<RefCell<dyn CmdGeneric>>) -> Self {
        let id = TimerId(TIMER_ID_SEQ.fetch_add(1, Ordering::Relaxed));
        Self {
            id,
            timer_loop,
            state: Rc::new(RefCell::new(TimerState {
                id,
                command,
                interval: 0,
                next_date: VLC_TICK_INVALID,
                one_shot: false,
            })),
        }
    }

    /// Convenience constructor wrapping any `FnMut()` closure in [`FnCommand`].
    pub fn from_fn<F>(timer_loop: X11TimerLoop, cmd_type: impl Into<String>, func: F) -> Self
    where
        F: FnMut() + 'static,
    {
        Self::new(
            timer_loop,
            Rc::new(RefCell::new(FnCommand::new(cmd_type, func))),
        )
    }

    /// (Re)starts the timer with `delay_ms` milliseconds (`X11Timer::start`).
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        let interval = vlc_tick_from_ms(delay_ms as i64);
        let now = self.timer_loop.now();
        {
            let mut state = self.state.borrow_mut();
            state.interval = interval;
            state.one_shot = one_shot;
            state.next_date = now.saturating_add(interval);
        }
        self.timer_loop.add_timer(self);
    }

    /// Stops the timer and removes it from the timer loop (`X11Timer::stop`).
    pub fn stop(&mut self) {
        self.timer_loop.remove_timer(self);
    }

    /// Returns the next scheduled execution tick (`X11Timer::getNextDate`).
    pub fn get_next_date(&self) -> VlcTick {
        self.state.borrow().next_date
    }

    /// Returns the configured interval in VLC ticks.
    pub fn interval(&self) -> VlcTick {
        self.state.borrow().interval
    }

    /// Returns whether this timer is configured as one-shot.
    pub fn is_one_shot(&self) -> bool {
        self.state.borrow().one_shot
    }

    /// Advances `next_date` by `interval`, executes the command, and returns `!one_shot`
    /// (`X11Timer::execute`).
    pub fn execute(&mut self) -> bool {
        let (cmd, keep) = {
            let mut state = self.state.borrow_mut();
            state.next_date = state.next_date.saturating_add(state.interval);
            (Rc::clone(&state.command), !state.one_shot)
        };
        cmd.borrow_mut().execute();
        keep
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct ManualClock {
        now: Cell<VlcTick>,
    }

    impl ManualClock {
        fn new(initial: VlcTick) -> Self {
            Self {
                now: Cell::new(initial),
            }
        }

        fn advance_ms(&self, ms: i64) {
            self.now
                .set(self.now.get().saturating_add(vlc_tick_from_ms(ms)));
        }
    }

    impl TimerClock for ManualClock {
        fn now(&self) -> VlcTick {
            self.now.get()
        }
    }

    struct MockPollSource {
        recorded_delays: Rc<RefCell<Vec<(i32, i32)>>>,
        interrupt_next: Rc<Cell<bool>>,
    }

    impl MockPollSource {
        fn new() -> (Self, Rc<RefCell<Vec<(i32, i32)>>>, Rc<Cell<bool>>) {
            let recorded_delays = Rc::new(RefCell::new(Vec::new()));
            let interrupt_next = Rc::new(Cell::new(false));
            (
                Self {
                    recorded_delays: Rc::clone(&recorded_delays),
                    interrupt_next: Rc::clone(&interrupt_next),
                },
                recorded_delays,
                interrupt_next,
            )
        }
    }

    impl X11PollSource for MockPollSource {
        fn poll_readable(&mut self, connection_number: i32, timeout_ms: i32) -> bool {
            self.recorded_delays
                .borrow_mut()
                .push((connection_number, timeout_ms));
            self.interrupt_next.get()
        }
    }

    #[test]
    fn start_computes_ticks_and_drop_unregisters() {
        let clock = Rc::new(ManualClock::new(1_000_000));
        let (poller, _, _) = MockPollSource::new();
        let timer_loop = X11TimerLoop::with_backend(42, clock, Box::new(poller));

        assert_eq!(timer_loop.connection_number(), 42);
        assert_eq!(timer_loop.timer_count(), 0);

        {
            let mut timer = X11Timer::from_fn(timer_loop.clone(), "TestCmd", || {});
            timer.start(25, false);
            assert_eq!(timer.interval(), 25_000);
            assert_eq!(timer.get_next_date(), 1_025_000);
            assert!(!timer.is_one_shot());
            assert_eq!(timer_loop.timer_count(), 1);

            // Restarting does not duplicate the entry in the timer loop.
            timer.start(50, true);
            assert_eq!(timer.interval(), 50_000);
            assert_eq!(timer.get_next_date(), 1_050_000);
            assert!(timer.is_one_shot());
            assert_eq!(timer_loop.timer_count(), 1);
        }

        // Dropping X11Timer invokes stop() and unregisters it.
        assert_eq!(timer_loop.timer_count(), 0);
    }

    #[test]
    fn wait_next_timer_fires_earliest_and_removes_oneshot() {
        let clock = Rc::new(ManualClock::new(10_000));
        let (poller, delays, _) = MockPollSource::new();
        let timer_loop = X11TimerLoop::with_backend(7, Rc::clone(&clock) as Rc<dyn TimerClock>, Box::new(poller));

        let hits_periodic = Rc::new(Cell::new(0u32));
        let hits_oneshot = Rc::new(Cell::new(0u32));

        let hp = Rc::clone(&hits_periodic);
        let mut periodic = X11Timer::from_fn(timer_loop.clone(), "Periodic", move || {
            hp.set(hp.get() + 1);
        });

        let ho = Rc::clone(&hits_oneshot);
        let mut oneshot = X11Timer::from_fn(timer_loop.clone(), "OneShot", move || {
            ho.set(ho.get() + 1);
        });

        periodic.start(50, false);
        oneshot.start(20, true);
        assert_eq!(timer_loop.timer_count(), 2);

        // Earliest timer is one-shot at +20ms.
        timer_loop.wait_next_timer();
        assert_eq!(delays.borrow().as_slice(), &[(7, 20)]);
        assert_eq!(hits_oneshot.get(), 1);
        assert_eq!(hits_periodic.get(), 0);
        assert_eq!(timer_loop.timer_count(), 1);

        // Advance past periodic timer deadline (t = 60ms) -> executes without sleeping.
        clock.advance_ms(50);
        timer_loop.wait_next_timer();
        assert_eq!(delays.borrow().len(), 1);
        assert_eq!(hits_periodic.get(), 1);
        assert_eq!(periodic.get_next_date(), 10_000 + vlc_tick_from_ms(100));
        assert_eq!(timer_loop.timer_count(), 1);
    }

    #[test]
    fn wait_next_timer_idle_and_interrupted_by_x11_event() {
        let clock = Rc::new(ManualClock::new(5_000));
        let (poller, delays, interrupt) = MockPollSource::new();
        let timer_loop = X11TimerLoop::with_backend(9, Rc::clone(&clock) as Rc<dyn TimerClock>, Box::new(poller));

        // Empty loop sleeps for X11_IDLE_SLEEP_MS (1000 ms).
        timer_loop.wait_next_timer();
        assert_eq!(delays.borrow().as_slice(), &[(9, X11_IDLE_SLEEP_MS)]);

        let fired = Rc::new(Cell::new(false));
        let f = Rc::clone(&fired);
        let mut timer = X11Timer::from_fn(timer_loop.clone(), "InterruptTest", move || {
            f.set(true);
        });
        timer.start(30, true);

        // Simulate X11 event interrupting poll: callback must not fire and timer remains.
        interrupt.set(true);
        timer_loop.wait_next_timer();
        assert_eq!(delays.borrow().as_slice(), &[(9, X11_IDLE_SLEEP_MS), (9, 30)]);
        assert!(!fired.get());
        assert_eq!(timer_loop.timer_count(), 1);
    }

    #[test]
    fn reentrant_loop_mutation_inside_callback_is_safe() {
        let clock = Rc::new(ManualClock::new(VLC_TICK_0));
        let (poller, _, _) = MockPollSource::new();
        let timer_loop = X11TimerLoop::with_backend(3, Rc::clone(&clock) as Rc<dyn TimerClock>, Box::new(poller));

        let spawned: Rc<RefCell<Option<X11Timer>>> = Rc::new(RefCell::new(None));
        let spawned_cb = Rc::clone(&spawned);
        let loop_cb = timer_loop.clone();

        let mut primary = X11Timer::from_fn(timer_loop.clone(), "Reentrant", move || {
            let mut follow_up = X11Timer::from_fn(loop_cb.clone(), "FollowUp", || {});
            follow_up.start(10, true);
            *spawned_cb.borrow_mut() = Some(follow_up);
        });
        primary.start(5, true);

        clock.advance_ms(5);
        timer_loop.wait_next_timer();

        // Primary one-shot was removed, follow-up added cleanly without borrow panics.
        assert_eq!(timer_loop.timer_count(), 1);
        drop(spawned.borrow_mut().take());
        assert_eq!(timer_loop.timer_count(), 0);
    }
}
