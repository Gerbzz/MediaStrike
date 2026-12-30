//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_timer.cpp`
//! (and its paired class contract from `win32_timer.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/win32/win32_timer.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides the Win32 skins2 timer implementation (`Win32Timer`) and Win32
//! `TIMERPROC` dispatch helper (`callback_timer`) over a safe pure-Rust
//! `Win32TimerBackend` abstraction, preserving start/stop lifecycle, one-shot
//! auto-stop on execution, and `WM_TIMER` message-queue draining on drop.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Win32 `WM_TIMER` window message identifier (`0x0113`).
pub const WM_TIMER: u32 = 0x0113;

/// Win32 `PeekMessage` flag: keep message in queue.
pub const PM_NOREMOVE: u32 = 0x0000;

/// Win32 `PeekMessage` flag: remove message from queue after reading.
pub const PM_REMOVE: u32 = 0x0001;

/// Safe handle representation for Win32 `HWND` (`0` = null window handle).
pub type Hwnd = usize;

/// Safe identifier representation for Win32 `UINT_PTR` timer event IDs.
pub type TimerId = usize;

static NEXT_TIMER_ID: AtomicUsize = AtomicUsize::new(1);

fn allocate_timer_id() -> TimerId {
    loop {
        let id = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
        if id != 0 {
            return id;
        }
    }
}

/// Pure-Rust representation of `CmdGeneric` (`modules/gui/skins2/commands/cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Execute the command payload.
    fn execute(&mut self);

    /// Return the command type identifier.
    fn get_type(&self) -> &str {
        ""
    }

    /// Check whether this command may be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Pure-Rust representation of `OSTimer` (`modules/gui/skins2/src/os_timer.hpp`).
pub trait OsTimer {
    /// (Re)start the timer with the given delay in milliseconds.
    /// If `one_shot` is `true`, stop it after the first execution of the callback.
    fn start(&mut self, delay: i32, one_shot: bool) -> VlcResult<()>;

    /// Stop the timer.
    fn stop(&mut self);
}

/// Safe pure-Rust representation of a Win32 `MSG` queued for a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Win32Msg {
    pub hwnd: Hwnd,
    pub message: u32,
    pub w_param: TimerId,
    pub l_param: usize,
    pub time_ms: u32,
}

/// Safe abstraction over the Win32 timer and window message-queue APIs
/// (`SetTimer`, `KillTimer`, `PeekMessage`, `PostMessage`).
pub trait Win32TimerBackend {
    /// Equivalent to Win32 `SetTimer(hwnd, id_event, elapse_ms, CallbackTimer)`.
    fn set_timer(&mut self, hwnd: Hwnd, id_event: TimerId, elapse_ms: u32) -> VlcResult<TimerId>;

    /// Equivalent to Win32 `KillTimer(hwnd, id_event)`.
    fn kill_timer(&mut self, hwnd: Hwnd, id_event: TimerId) -> bool;

    /// Equivalent to Win32 `PeekMessage(&msg, hwnd, msg_filter_min, msg_filter_max, remove_msg)`.
    fn peek_message(
        &mut self,
        hwnd: Hwnd,
        msg_filter_min: u32,
        msg_filter_max: u32,
        remove_msg: u32,
    ) -> Option<Win32Msg>;

    /// Equivalent to Win32 `PostMessage(hwnd, msg, w_param, l_param)`.
    fn post_message(&mut self, hwnd: Hwnd, msg: u32, w_param: TimerId, l_param: usize) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveTimerEntry {
    elapse_ms: u32,
    next_fire_ms: u32,
}

/// Deterministic in-memory Win32 timer registry and message queue.
#[derive(Debug, Default)]
pub struct InMemoryWin32Backend {
    clock_ms: u32,
    timers: BTreeMap<(Hwnd, TimerId), ActiveTimerEntry>,
    queue: VecDeque<Win32Msg>,
}

impl InMemoryWin32Backend {
    /// Create an empty Win32 timer backend with clock at `0` ms.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current simulated millisecond clock (`GetTickCount` / `dwTime`).
    pub fn clock_ms(&self) -> u32 {
        self.clock_ms
    }

    /// Number of currently armed timers.
    pub fn active_timer_count(&self) -> usize {
        self.timers.len()
    }

    /// Check whether `(hwnd, id_event)` is currently armed.
    pub fn is_timer_active(&self, hwnd: Hwnd, id_event: TimerId) -> bool {
        self.timers.contains_key(&(hwnd, id_event))
    }

    /// Number of messages currently in the simulated window message queue.
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// Advance the simulated clock by `delta_ms` and enqueue `WM_TIMER` messages
    /// for every armed timer whose deadline has elapsed.
    pub fn advance_time(&mut self, delta_ms: u32) -> usize {
        self.clock_ms = self.clock_ms.saturating_add(delta_ms);
        let mut due_ids = Vec::new();
        for (&(hwnd, id_event), entry) in &mut self.timers {
            if self.clock_ms >= entry.next_fire_ms {
                let step = entry.elapse_ms.max(1);
                entry.next_fire_ms = self.clock_ms.saturating_add(step);
                due_ids.push((hwnd, id_event));
            }
        }
        let fired = due_ids.len();
        for (hwnd, id_event) in due_ids {
            self.queue.push_back(Win32Msg {
                hwnd,
                message: WM_TIMER,
                w_param: id_event,
                l_param: 0,
                time_ms: self.clock_ms,
            });
        }
        fired
    }
}

impl Win32TimerBackend for InMemoryWin32Backend {
    fn set_timer(&mut self, hwnd: Hwnd, id_event: TimerId, elapse_ms: u32) -> VlcResult<TimerId> {
        if id_event == 0 {
            return Err(VlcError::InvalidArg(
                "Win32 timer id_event must be non-zero".to_owned(),
            ));
        }
        let step = elapse_ms.max(1);
        self.timers.insert(
            (hwnd, id_event),
            ActiveTimerEntry {
                elapse_ms,
                next_fire_ms: self.clock_ms.saturating_add(step),
            },
        );
        Ok(id_event)
    }

    fn kill_timer(&mut self, hwnd: Hwnd, id_event: TimerId) -> bool {
        self.timers.remove(&(hwnd, id_event)).is_some()
    }

    fn peek_message(
        &mut self,
        hwnd: Hwnd,
        msg_filter_min: u32,
        msg_filter_max: u32,
        remove_msg: u32,
    ) -> Option<Win32Msg> {
        let match_all = msg_filter_min == 0 && msg_filter_max == 0;
        let idx = self.queue.iter().position(|msg| {
            let hwnd_ok = hwnd == 0 || msg.hwnd == hwnd;
            let range_ok =
                match_all || (msg.message >= msg_filter_min && msg.message <= msg_filter_max);
            hwnd_ok && range_ok
        })?;

        if (remove_msg & PM_REMOVE) != 0 {
            self.queue.remove(idx)
        } else {
            self.queue.get(idx).cloned()
        }
    }

    fn post_message(&mut self, hwnd: Hwnd, msg: u32, w_param: TimerId, l_param: usize) -> bool {
        self.queue.push_back(Win32Msg {
            hwnd,
            message: msg,
            w_param,
            l_param,
            time_ms: self.clock_ms,
        });
        true
    }
}

/// Win32-specific timer (`Win32Timer` in `modules/gui/skins2/win32/win32_timer.cpp`).
pub struct Win32Timer<C: CmdGeneric, B: Win32TimerBackend = InMemoryWin32Backend> {
    intf_id: usize,
    command: C,
    interval_ms: i32,
    one_shot: bool,
    hwnd: Hwnd,
    timer_id: TimerId,
    running: bool,
    backend: Arc<Mutex<B>>,
}

impl<C: CmdGeneric> Win32Timer<C, InMemoryWin32Backend> {
    /// Construct a `Win32Timer` backed by a fresh `InMemoryWin32Backend`.
    pub fn with_in_memory_backend(intf_id: usize, command: C, hwnd: Hwnd) -> Self {
        Self::new(
            intf_id,
            command,
            hwnd,
            Arc::new(Mutex::new(InMemoryWin32Backend::new())),
        )
    }
}

impl<C: CmdGeneric, B: Win32TimerBackend> Win32Timer<C, B> {
    /// Construct a new `Win32Timer` attached to `hwnd` and `backend`
    /// (mirrors `Win32Timer::Win32Timer(intf_thread_t *pIntf, CmdGeneric &rCmd, HWND hWnd)`).
    pub fn new(intf_id: usize, command: C, hwnd: Hwnd, backend: Arc<Mutex<B>>) -> Self {
        Self {
            intf_id,
            command,
            interval_ms: 0,
            one_shot: false,
            hwnd,
            timer_id: allocate_timer_id(),
            running: false,
            backend,
        }
    }

    fn lock_backend(&self) -> MutexGuard<'_, B> {
        match self.backend.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    /// Associated VLC interface identifier (`pIntf`).
    pub fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Window handle (`m_hWnd`) to which the timer is attached.
    pub fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Unique `UINT_PTR` timer identifier passed as `idEvent` to `SetTimer`/`KillTimer`.
    pub fn timer_id(&self) -> TimerId {
        self.timer_id
    }

    /// Configured interval in milliseconds (`m_interval`).
    pub fn interval_ms(&self) -> i32 {
        self.interval_ms
    }

    /// Configured interval expressed as a `VlcTick` via `vlc_tick_from_ms`.
    pub fn interval_tick(&self) -> VlcTick {
        if self.interval_ms <= 0 {
            VLC_TICK_INVALID
        } else {
            vlc_tick_from_ms(self.interval_ms as i64)
        }
    }

    /// Whether the timer stops after the first callback execution (`m_oneShot`).
    pub fn is_one_shot(&self) -> bool {
        self.one_shot
    }

    /// Whether the timer is currently armed.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Borrow the underlying command (`m_rCommand`).
    pub fn command(&self) -> &C {
        &self.command
    }

    /// Mutably borrow the underlying command (`m_rCommand`).
    pub fn command_mut(&mut self) -> &mut C {
        &mut self.command
    }

    /// Shared handle to the timer backend.
    pub fn backend(&self) -> &Arc<Mutex<B>> {
        &self.backend
    }

    /// (Re)start the timer with `delay` in milliseconds (`Win32Timer::start`).
    pub fn start(&mut self, delay: i32, one_shot: bool) -> VlcResult<()> {
        if delay < 0 {
            return Err(VlcError::InvalidArg(format!(
                "Win32Timer delay must be non-negative, got {delay}"
            )));
        }
        self.interval_ms = delay;
        self.one_shot = one_shot;
        {
            let mut backend = self.lock_backend();
            backend.set_timer(self.hwnd, self.timer_id, delay as u32)?;
        }
        self.running = true;
        Ok(())
    }

    /// Stop the timer (`Win32Timer::stop`).
    pub fn stop(&mut self) {
        {
            let mut backend = self.lock_backend();
            backend.kill_timer(self.hwnd, self.timer_id);
        }
        self.running = false;
    }

    /// Execute the command and stop the timer if `one_shot` is set (`Win32Timer::execute`).
    pub fn execute(&mut self) {
        self.command.execute();
        if self.one_shot {
            self.stop();
        }
    }

    /// Drain pending `WM_TIMER` messages for `self.hwnd`, discarding those belonging
    /// to `self.timer_id` and re-posting messages belonging to other timers in order.
    pub fn discard_pending_timer_messages(&mut self) -> usize {
        let mut backend = self.lock_backend();
        let mut preserved = Vec::new();
        let mut discarded = 0usize;

        while let Some(msg) = backend.peek_message(self.hwnd, WM_TIMER, WM_TIMER, PM_REMOVE) {
            if msg.w_param == self.timer_id {
                discarded += 1;
            } else {
                preserved.push(msg);
            }
        }

        for msg in preserved {
            backend.post_message(self.hwnd, WM_TIMER, msg.w_param, msg.l_param);
        }

        discarded
    }
}

impl<C: CmdGeneric, B: Win32TimerBackend> OsTimer for Win32Timer<C, B> {
    fn start(&mut self, delay: i32, one_shot: bool) -> VlcResult<()> {
        Win32Timer::start(self, delay, one_shot)
    }

    fn stop(&mut self) {
        Win32Timer::stop(self);
    }
}

impl<C: CmdGeneric, B: Win32TimerBackend> Drop for Win32Timer<C, B> {
    /// Mirrors `Win32Timer::~Win32Timer()`: stop the timer and discard any queued
    /// `WM_TIMER` messages belonging to this timer instance.
    fn drop(&mut self) {
        self.stop();
        let _ = self.discard_pending_timer_messages();
    }
}

/// Safe Rust counterpart of Win32 `CallbackTimer(HWND hwnd, UINT uMsg, UINT_PTR idEvent, DWORD dwTime)`.
///
/// Verifies that `id_event` matches `timer.timer_id()` and dispatches `timer.execute()`.
pub fn callback_timer<C: CmdGeneric, B: Win32TimerBackend>(
    _hwnd: Hwnd,
    _u_msg: u32,
    id_event: TimerId,
    _dw_time: u32,
    timer: &mut Win32Timer<C, B>,
) -> VlcResult<()> {
    if id_event != timer.timer_id() {
        return Err(VlcError::InvalidArg(format!(
            "CallbackTimer idEvent {id_event} does not match timer {}",
            timer.timer_id()
        )));
    }
    timer.execute();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CounterCmd {
        count: usize,
    }

    impl CounterCmd {
        fn new() -> Self {
            Self { count: 0 }
        }
    }

    impl CmdGeneric for CounterCmd {
        fn execute(&mut self) {
            self.count += 1;
        }

        fn get_type(&self) -> &str {
            "CounterCmd"
        }
    }

    #[test]
    fn test_start_stop_and_tick_conversion() {
        let mut timer = Win32Timer::with_in_memory_backend(1, CounterCmd::new(), 0x1001);
        assert!(!timer.is_running());
        assert_eq!(timer.interval_tick(), VLC_TICK_INVALID);

        assert!(matches!(
            timer.start(-5, false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(!timer.is_running());

        timer.start(250, false).expect("valid start");
        assert!(timer.is_running());
        assert_eq!(timer.interval_ms(), 250);
        assert_eq!(ms_from_vlc_tick(timer.interval_tick()), 250);
        assert!(!timer.is_one_shot());
        {
            let backend = timer.backend().lock().expect("backend lock");
            assert!(backend.is_timer_active(0x1001, timer.timer_id()));
        }

        timer.stop();
        assert!(!timer.is_running());
        {
            let backend = timer.backend().lock().expect("backend lock");
            assert!(!backend.is_timer_active(0x1001, timer.timer_id()));
        }
    }

    #[test]
    fn test_callback_timer_one_shot_stops_after_execute() {
        let mut timer = Win32Timer::with_in_memory_backend(2, CounterCmd::new(), 0x2002);
        timer.start(50, true).expect("one-shot start");
        assert!(timer.is_running());

        let wrong_id = timer.timer_id() + 999;
        assert!(matches!(
            callback_timer(0x2002, WM_TIMER, wrong_id, 50, &mut timer),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(timer.command().count, 0);
        assert!(timer.is_running());

        let id = timer.timer_id();
        callback_timer(0x2002, WM_TIMER, id, 50, &mut timer).expect("callback executes");
        assert_eq!(timer.command().count, 1);
        assert!(!timer.is_running());
        assert_eq!(timer.backend().lock().expect("lock").active_timer_count(), 0);
    }

    #[test]
    fn test_repeating_timer_stays_active_across_executions() {
        let backend = Arc::new(Mutex::new(InMemoryWin32Backend::new()));
        let mut timer = Win32Timer::new(3, CounterCmd::new(), 0x3003, Arc::clone(&backend));
        let os_timer: &mut dyn OsTimer = &mut timer;
        os_timer.start(100, false).expect("repeating start");

        for step in 0..3 {
            let fired = backend.lock().expect("lock").advance_time(100);
            assert_eq!(fired, 1);
            let msg = backend
                .lock()
                .expect("lock")
                .peek_message(0x3003, WM_TIMER, WM_TIMER, PM_REMOVE)
                .expect("WM_TIMER queued");
            callback_timer(msg.hwnd, msg.message, msg.w_param, msg.time_ms, &mut timer)
                .expect("dispatch");
            assert_eq!(timer.command().count, step + 1);
            assert!(timer.is_running());
        }

        timer.stop();
        assert!(!timer.is_running());
    }

    #[test]
    fn test_drop_discards_only_own_wm_timer_messages() {
        let backend = Arc::new(Mutex::new(InMemoryWin32Backend::new()));
        let hwnd: Hwnd = 0x4004;

        let mut timer_a = Win32Timer::new(4, CounterCmd::new(), hwnd, Arc::clone(&backend));
        let mut timer_b = Win32Timer::new(4, CounterCmd::new(), hwnd, Arc::clone(&backend));
        let id_a = timer_a.timer_id();
        let id_b = timer_b.timer_id();

        timer_a.start(20, false).expect("start A");
        timer_b.start(20, false).expect("start B");

        {
            let mut b = backend.lock().expect("lock");
            b.post_message(hwnd, WM_TIMER, id_a, 0);
            b.post_message(hwnd, WM_TIMER, id_b, 11);
            b.post_message(hwnd, WM_TIMER + 1, id_a, 22);
            b.post_message(hwnd, WM_TIMER, id_a, 0);
            assert_eq!(b.queue_len(), 4);
        }

        drop(timer_a);

        let mut b = backend.lock().expect("lock");
        assert!(!b.is_timer_active(hwnd, id_a));
        assert!(b.is_timer_active(hwnd, id_b));
        assert_eq!(b.queue_len(), 2);

        let first = b.peek_message(hwnd, 0, 0, PM_REMOVE).expect("first msg");
        assert_eq!(first.message, WM_TIMER + 1);
        assert_eq!(first.l_param, 22);

        let second = b.peek_message(hwnd, 0, 0, PM_REMOVE).expect("second msg");
        assert_eq!(second.message, WM_TIMER);
        assert_eq!(second.w_param, id_b);
        assert_eq!(second.l_param, 11);
    }
}
