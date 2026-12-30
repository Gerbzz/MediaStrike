//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_timer.cpp`
//! (with its companion interface declarations from `os2_timer.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/os2/os2_timer.cpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later compatibility per MediaStrike crate policy.
//!
//! In upstream VLC (`OS2_SKINS`), `OS2Timer` implements `OSTimer` on OS/2 Presentation
//! Manager (PM) by registering the `"OS2Timer Window Class"` window class, creating an
//! invisible object window (`HWND_OBJECT`), attaching the timer instance via
//! `WinSetWindowPtr`, and driving `WinStartTimer`/`WinStopTimer` with `ID_TIMER`.
//! When `WM_TIMER` arrives, `TimerWindowProc` retrieves the instance with
//! `WinQueryWindowPtr` and invokes `OS2Timer::execute()`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Upstream `OS2_TIMER_CLASS` window class name.
pub const OS2_TIMER_CLASS: &str = "OS2Timer Window Class";

/// Upstream `ID_TIMER` identifier passed to `WinStartTimer` / `WinStopTimer`.
pub const ID_TIMER: u32 = 0x100;

/// OS/2 Presentation Manager `WM_TIMER` window message identifier.
pub const WM_TIMER: u32 = 0x0024;

/// OS/2 Presentation Manager `NULLHANDLE` sentinel.
pub const NULLHANDLE: Hwnd = 0;

/// OS/2 Presentation Manager `HWND_OBJECT` parent handle for message-only object windows.
pub const HWND_OBJECT: Hwnd = 1;

/// OS/2 Presentation Manager `HWND_TOP` Z-order placement constant.
pub const HWND_TOP: Hwnd = 3;

/// Size in bytes requested for extra window words (`sizeof(PVOID)`).
pub const SIZEOF_PVOID: usize = std::mem::size_of::<usize>();

/// OS/2 anchor block handle (`HAB`).
pub type Hab = usize;

/// OS/2 window handle (`HWND`).
pub type Hwnd = usize;

/// OS/2 message parameter (`MPARAM`).
pub type MParam = usize;

/// OS/2 message result (`MRESULT`).
pub type MResult = usize;

/// OS/2 window procedure signature (`PFNWP`).
pub type WindowProc = fn(&Os2PmContext, Hwnd, u32, MParam, MParam) -> MResult;

/// Rust equivalent of VLC skins2 `CmdGeneric` (`modules/gui/skins2/commands/cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command action.
    fn execute(&mut self);

    /// Returns the command type name.
    fn get_type(&self) -> &str {
        ""
    }
}

/// Convenience `CmdGeneric` adapter wrapping any `FnMut()` closure.
pub struct FnCommand<F>
where
    F: FnMut(),
{
    name: String,
    func: F,
}

impl<F> FnCommand<F>
where
    F: FnMut(),
{
    /// Creates a new closure-backed command with an optional type label.
    pub fn new(name: impl Into<String>, func: F) -> Self {
        Self {
            name: name.into(),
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
        &self.name
    }
}

/// Rust equivalent of VLC skins2 `OSTimer` (`modules/gui/skins2/src/os_timer.hpp`).
pub trait OsTimer {
    /// (Re)starts the timer with the given delay in milliseconds.
    /// If `one_shot` is true, stops the timer after the first execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stops the timer if active.
    fn stop(&mut self);
}

trait TimerExecutable {
    fn execute_callback(&self);
}

#[derive(Clone)]
struct RegisteredClass {
    wnd_proc: WindowProc,
    cb_wnd_data: usize,
}

struct WindowRecord {
    parent: Hwnd,
    class_name: String,
    extra_ptr: Option<Weak<dyn TimerExecutable>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActivePmTimer {
    hwnd: Hwnd,
    id_timer: u32,
    timeout_ms: u32,
    elapsed_ms: u32,
}

struct PmState {
    next_hwnd: Hwnd,
    classes: HashMap<String, RegisteredClass>,
    windows: HashMap<Hwnd, WindowRecord>,
    timers: HashMap<(Hwnd, u32), ActivePmTimer>,
}

impl Default for PmState {
    fn default() -> Self {
        Self {
            // Reserve 0 (`NULLHANDLE`), 1 (`HWND_OBJECT`), and 3 (`HWND_TOP`).
            next_hwnd: 0x1000,
            classes: HashMap::new(),
            windows: HashMap::new(),
            timers: HashMap::new(),
        }
    }
}

/// Safe pure-Rust model of the OS/2 Presentation Manager window/timer subsystem
/// used by `os2_timer.cpp` (`WinRegisterClass`, `WinCreateWindow`, `WinSetWindowPtr`,
/// `WinQueryWindowPtr`, `WinStartTimer`, `WinStopTimer`, `WinDestroyWindow`,
/// and `WinDefWindowProc`).
pub struct Os2PmContext {
    inner: Mutex<PmState>,
}

impl Default for Os2PmContext {
    fn default() -> Self {
        Self::new()
    }
}

impl Os2PmContext {
    /// Creates an empty OS/2 PM context.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(PmState::default()),
        }
    }

    /// Mirrors `WinRegisterClass`.
    pub fn win_register_class(
        &self,
        _hab: Hab,
        class_name: &str,
        wnd_proc: WindowProc,
        _style: u32,
        cb_wnd_data: usize,
    ) -> bool {
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard.classes.insert(
            class_name.to_string(),
            RegisteredClass {
                wnd_proc,
                cb_wnd_data,
            },
        );
        true
    }

    /// Returns `true` if `class_name` has been registered via `win_register_class`.
    pub fn is_class_registered(&self, class_name: &str) -> bool {
        let guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard.classes.contains_key(class_name)
    }

    /// Returns the extra window byte count configured for `class_name`, if registered.
    pub fn class_extra_bytes(&self, class_name: &str) -> Option<usize> {
        let guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard.classes.get(class_name).map(|c| c.cb_wnd_data)
    }

    /// Mirrors `WinCreateWindow`. Returns `NULLHANDLE` if the class is not registered.
    #[allow(clippy::too_many_arguments)]
    pub fn win_create_window(
        &self,
        parent: Hwnd,
        class_name: &str,
        _title: &str,
        _style: u32,
        _x: i32,
        _y: i32,
        _cx: i32,
        _cy: i32,
        _owner: Hwnd,
        _insert_behind: Hwnd,
    ) -> Hwnd {
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        if !guard.classes.contains_key(class_name) {
            return NULLHANDLE;
        }
        let hwnd = guard.next_hwnd;
        guard.next_hwnd = guard.next_hwnd.saturating_add(1);
        guard.windows.insert(
            hwnd,
            WindowRecord {
                parent,
                class_name: class_name.to_string(),
                extra_ptr: None,
            },
        );
        hwnd
    }

    /// Mirrors `WinDestroyWindow`.
    pub fn win_destroy_window(&self, hwnd: Hwnd) -> bool {
        if hwnd == NULLHANDLE {
            return false;
        }
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard.timers.retain(|(w, _), _| *w != hwnd);
        guard.windows.remove(&hwnd).is_some()
    }

    fn win_set_window_ptr(
        &self,
        hwnd: Hwnd,
        index: usize,
        ptr: Weak<dyn TimerExecutable>,
    ) -> bool {
        if hwnd == NULLHANDLE || index != 0 {
            return false;
        }
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        let Some(win) = guard.windows.get_mut(&hwnd) else {
            return false;
        };
        win.extra_ptr = Some(ptr);
        true
    }

    fn win_query_window_ptr(&self, hwnd: Hwnd, index: usize) -> Option<Arc<dyn TimerExecutable>> {
        if hwnd == NULLHANDLE || index != 0 {
            return None;
        }
        let guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard
            .windows
            .get(&hwnd)
            .and_then(|win| win.extra_ptr.as_ref())
            .and_then(Weak::upgrade)
    }

    /// Mirrors `WinStartTimer`.
    pub fn win_start_timer(&self, _hab: Hab, hwnd: Hwnd, id_timer: u32, timeout_ms: u32) -> bool {
        if hwnd == NULLHANDLE {
            return false;
        }
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        if !guard.windows.contains_key(&hwnd) {
            return false;
        }
        guard.timers.insert(
            (hwnd, id_timer),
            ActivePmTimer {
                hwnd,
                id_timer,
                timeout_ms,
                elapsed_ms: 0,
            },
        );
        true
    }

    /// Mirrors `WinStopTimer`.
    pub fn win_stop_timer(&self, _hab: Hab, hwnd: Hwnd, id_timer: u32) -> bool {
        if hwnd == NULLHANDLE {
            return false;
        }
        let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
        guard.timers.remove(&(hwnd, id_timer)).is_some()
    }

    /// Dispatches a window message to the window's registered `WindowProc`.
    pub fn dispatch_message(&self, hwnd: Hwnd, msg: u32, mp1: MParam, mp2: MParam) -> MResult {
        let wnd_proc = {
            let guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
            guard
                .windows
                .get(&hwnd)
                .and_then(|win| guard.classes.get(&win.class_name))
                .map(|cls| cls.wnd_proc)
        };
        match wnd_proc {
            Some(proc_fn) => proc_fn(self, hwnd, msg, mp1, mp2),
            None => win_def_window_proc(hwnd, msg, mp1, mp2),
        }
    }

    /// Advances simulated PM time by `delta_ms`, firing any due timers via their
    /// registered window procedures (`WM_TIMER`) and returning total callback dispatches.
    pub fn advance_time_ms(&self, delta_ms: u32) -> usize {
        let due_list: Vec<(Hwnd, u32)> = {
            let mut guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
            let mut due = Vec::new();
            for timer in guard.timers.values_mut() {
                timer.elapsed_ms = timer.elapsed_ms.saturating_add(delta_ms);
                if timer.timeout_ms == 0 {
                    timer.elapsed_ms = 0;
                    due.push((timer.hwnd, timer.id_timer));
                } else {
                    while timer.elapsed_ms >= timer.timeout_ms {
                        timer.elapsed_ms -= timer.timeout_ms;
                        due.push((timer.hwnd, timer.id_timer));
                    }
                }
            }
            due
        };

        let mut fired = 0;
        for (hwnd, id_timer) in due_list {
            let still_active = {
                let guard = self.inner.lock().expect("Os2PmContext mutex poisoned");
                guard.timers.contains_key(&(hwnd, id_timer))
            };
            if still_active {
                self.dispatch_message(hwnd, WM_TIMER, id_timer as MParam, 0);
                fired += 1;
            }
        }
        fired
    }

    /// Returns the number of currently active PM windows.
    pub fn window_count(&self) -> usize {
        self.inner
            .lock()
            .expect("Os2PmContext mutex poisoned")
            .windows
            .len()
    }

    /// Returns the number of currently running PM timers.
    pub fn active_timer_count(&self) -> usize {
        self.inner
            .lock()
            .expect("Os2PmContext mutex poisoned")
            .timers
            .len()
    }

    /// Returns the parent handle of `hwnd`, if the window exists.
    pub fn window_parent(&self, hwnd: Hwnd) -> Option<Hwnd> {
        self.inner
            .lock()
            .expect("Os2PmContext mutex poisoned")
            .windows
            .get(&hwnd)
            .map(|w| w.parent)
    }
}

/// Mirrors OS/2 `WinDefWindowProc`.
pub fn win_def_window_proc(_hwnd: Hwnd, _msg: u32, _mp1: MParam, _mp2: MParam) -> MResult {
    0
}

/// Rust port of `TimerWindowProc` from `modules/gui/skins2/os2/os2_timer.cpp`.
pub fn timer_window_proc(
    pm: &Os2PmContext,
    hwnd: Hwnd,
    msg: u32,
    mp1: MParam,
    mp2: MParam,
) -> MResult {
    if msg == WM_TIMER {
        if let Some(timer) = pm.win_query_window_ptr(hwnd, 0) {
            timer.execute_callback();
        }
        return 0;
    }

    win_def_window_proc(hwnd, msg, mp1, mp2)
}

struct TimerState<C: CmdGeneric> {
    command: Option<C>,
    interval: VlcTick,
    one_shot: bool,
    hwnd: Hwnd,
    hwnd_timer: Hwnd,
}

struct TimerCell<C: CmdGeneric> {
    pm: Arc<Os2PmContext>,
    state: Mutex<TimerState<C>>,
}

impl<C: CmdGeneric> TimerCell<C> {
    fn stop(&self) {
        let old_hwnd = {
            let mut guard = self.state.lock().expect("Os2Timer mutex poisoned");
            if guard.hwnd_timer == NULLHANDLE {
                return;
            }
            let h = guard.hwnd_timer;
            guard.hwnd_timer = NULLHANDLE;
            h
        };

        self.pm.win_stop_timer(0, old_hwnd, ID_TIMER);
        self.pm.win_destroy_window(old_hwnd);
    }

    fn execute(&self) {
        let (mut cmd, one_shot) = {
            let mut guard = self.state.lock().expect("Os2Timer mutex poisoned");
            (guard.command.take(), guard.one_shot)
        };

        if let Some(ref mut c) = cmd {
            c.execute();
        }

        {
            let mut guard = self.state.lock().expect("Os2Timer mutex poisoned");
            if guard.command.is_none() {
                guard.command = cmd;
            }
        }

        if one_shot {
            self.stop();
        }
    }
}

impl<C: CmdGeneric> TimerExecutable for TimerCell<C> {
    fn execute_callback(&self) {
        self.execute();
    }
}

/// OS/2-specific timer (`OS2Timer` in `modules/gui/skins2/os2/os2_timer.cpp`).
pub struct Os2Timer<C: CmdGeneric + 'static> {
    cell: Arc<TimerCell<C>>,
}

impl<C: CmdGeneric + 'static> Os2Timer<C> {
    /// Constructs a new `Os2Timer`, registering `OS2_TIMER_CLASS` with the
    /// default Presentation Manager context (`OS2Timer::OS2Timer`).
    pub fn new(cmd: C, hwnd: Hwnd) -> Self {
        Self::with_context(Arc::new(Os2PmContext::new()), cmd, hwnd)
    }

    /// Constructs a new `Os2Timer` bound to a shared `Os2PmContext`, registering
    /// `OS2_TIMER_CLASS` with `timer_window_proc` and `SIZEOF_PVOID` extra bytes.
    pub fn with_context(pm: Arc<Os2PmContext>, cmd: C, hwnd: Hwnd) -> Self {
        pm.win_register_class(0, OS2_TIMER_CLASS, timer_window_proc, 0, SIZEOF_PVOID);
        let cell = Arc::new(TimerCell {
            pm,
            state: Mutex::new(TimerState {
                command: Some(cmd),
                interval: 0,
                one_shot: false,
                hwnd,
                hwnd_timer: NULLHANDLE,
            }),
        });
        Self { cell }
    }

    /// Returns the attached target window handle (`m_hWnd`).
    pub fn target_hwnd(&self) -> Hwnd {
        self.cell
            .state
            .lock()
            .expect("Os2Timer mutex poisoned")
            .hwnd
    }

    /// Returns the internal timer object-window handle (`m_hwndTimer`), or `NULLHANDLE` if stopped.
    pub fn timer_hwnd(&self) -> Hwnd {
        self.cell
            .state
            .lock()
            .expect("Os2Timer mutex poisoned")
            .hwnd_timer
    }

    /// Returns the configured interval as a `VlcTick` (`m_interval`).
    pub fn interval_tick(&self) -> VlcTick {
        self.cell
            .state
            .lock()
            .expect("Os2Timer mutex poisoned")
            .interval
    }

    /// Returns the configured interval in milliseconds.
    pub fn interval_ms(&self) -> i64 {
        ms_from_vlc_tick(self.interval_tick())
    }

    /// Returns whether the timer is configured as one-shot (`m_oneShot`).
    pub fn is_one_shot(&self) -> bool {
        self.cell
            .state
            .lock()
            .expect("Os2Timer mutex poisoned")
            .one_shot
    }

    /// Returns `true` if the timer window is currently active.
    pub fn is_running(&self) -> bool {
        self.timer_hwnd() != NULLHANDLE
    }

    /// Returns a reference handle to the underlying PM context.
    pub fn pm_context(&self) -> &Arc<Os2PmContext> {
        &self.cell.pm
    }

    /// Executes the attached command and stops the timer if `one_shot` is set (`OS2Timer::execute`).
    pub fn execute(&self) {
        self.cell.execute();
    }

    /// Runs a closure with immutable access to the underlying command when idle.
    pub fn with_command<R>(&self, f: impl FnOnce(&C) -> R) -> VlcResult<R> {
        let guard = self.cell.state.lock().expect("Os2Timer mutex poisoned");
        guard
            .command
            .as_ref()
            .map(f)
            .ok_or_else(|| VlcError::Generic("command currently executing".to_string()))
    }
}

impl<C: CmdGeneric + 'static> OsTimer for Os2Timer<C> {
    /// Mirrors `OS2Timer::start(int delay, bool oneShot)`.
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        // Stop any previously running timer window before creating a new one on restart.
        self.cell.stop();

        let timeout_ms = delay_ms.max(0) as u32;
        let interval = vlc_tick_from_ms(delay_ms as i64);

        let hwnd_timer = self.cell.pm.win_create_window(
            HWND_OBJECT,
            OS2_TIMER_CLASS,
            "",
            0,
            0,
            0,
            0,
            0,
            NULLHANDLE,
            HWND_TOP,
        );

        {
            let mut guard = self.cell.state.lock().expect("Os2Timer mutex poisoned");
            guard.interval = interval;
            guard.one_shot = one_shot;
            guard.hwnd_timer = hwnd_timer;
        }

        if hwnd_timer != NULLHANDLE {
            let weak = Arc::downgrade(&self.cell) as Weak<dyn TimerExecutable>;
            self.cell.pm.win_set_window_ptr(hwnd_timer, 0, weak);
            self.cell
                .pm
                .win_start_timer(0, hwnd_timer, ID_TIMER, timeout_ms);
        }
    }

    /// Mirrors `OS2Timer::stop()`.
    fn stop(&mut self) {
        self.cell.stop();
    }
}

impl<C: CmdGeneric + 'static> Drop for Os2Timer<C> {
    /// Mirrors `OS2Timer::~OS2Timer()`.
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn registers_class_and_manages_one_shot_lifecycle() {
        let pm = Arc::new(Os2PmContext::new());
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        let mut timer = Os2Timer::with_context(
            Arc::clone(&pm),
            FnCommand::new("one_shot", move || {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            }),
            42,
        );

        assert!(pm.is_class_registered(OS2_TIMER_CLASS));
        assert_eq!(pm.class_extra_bytes(OS2_TIMER_CLASS), Some(SIZEOF_PVOID));
        assert_eq!(timer.target_hwnd(), 42);
        assert_eq!(timer.timer_hwnd(), NULLHANDLE);

        timer.start(25, true);
        assert!(timer.is_running());
        assert!(timer.is_one_shot());
        assert_eq!(timer.interval_ms(), 25);
        assert_eq!(timer.interval_tick(), vlc_tick_from_ms(25));
        assert_eq!(pm.window_parent(timer.timer_hwnd()), Some(HWND_OBJECT));
        assert_eq!(pm.window_count(), 1);
        assert_eq!(pm.active_timer_count(), 1);

        // Advancing before timeout should not fire.
        assert_eq!(pm.advance_time_ms(20), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 0);

        // Reaching 25ms fires once and auto-stops because one_shot == true.
        assert_eq!(pm.advance_time_ms(5), 1);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!timer.is_running());
        assert_eq!(timer.timer_hwnd(), NULLHANDLE);
        assert_eq!(pm.window_count(), 0);
        assert_eq!(pm.active_timer_count(), 0);

        // Further time advances do not re-fire.
        assert_eq!(pm.advance_time_ms(100), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn periodic_timer_fires_repeatedly_until_stopped_or_dropped() {
        let pm = Arc::new(Os2PmContext::new());
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        {
            let mut timer = Os2Timer::with_context(
                Arc::clone(&pm),
                FnCommand::new("periodic", move || {
                    hits_clone.fetch_add(1, Ordering::SeqCst);
                }),
                99,
            );

            timer.start(10, false);
            assert_eq!(pm.advance_time_ms(35), 3);
            assert_eq!(hits.load(Ordering::SeqCst), 3);
            assert!(timer.is_running());

            // Non-timer messages fall through to WinDefWindowProc cleanly.
            let res = pm.dispatch_message(timer.timer_hwnd(), WM_TIMER + 1, 0, 0);
            assert_eq!(res, 0);
            assert_eq!(hits.load(Ordering::SeqCst), 3);
        }

        // Drop must stop and destroy the underlying PM timer window.
        assert_eq!(pm.window_count(), 0);
        assert_eq!(pm.active_timer_count(), 0);
    }

    #[test]
    fn restart_replaces_previous_window_and_stop_is_idempotent() {
        let pm = Arc::new(Os2PmContext::new());
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);

        let mut timer = Os2Timer::with_context(
            Arc::clone(&pm),
            FnCommand::new("restart", move || {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            }),
            7,
        );

        // Stopping before starting is a safe no-op.
        timer.stop();
        assert!(!timer.is_running());

        timer.start(50, false);
        let first_hwnd = timer.timer_hwnd();
        assert_ne!(first_hwnd, NULLHANDLE);

        // Restarting cleans up the previous window instead of leaking it.
        timer.start(15, true);
        let second_hwnd = timer.timer_hwnd();
        assert_ne!(second_hwnd, NULLHANDLE);
        assert_ne!(first_hwnd, second_hwnd);
        assert_eq!(pm.window_count(), 1);
        assert_eq!(pm.active_timer_count(), 1);

        timer.stop();
        timer.stop();
        assert_eq!(pm.window_count(), 0);
        assert_eq!(pm.active_timer_count(), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn direct_execute_honors_one_shot_and_exposes_command_metadata() {
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);
        let mut timer = Os2Timer::new(
            FnCommand::new("CmdScroll", move || {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            }),
            123,
        );

        assert_eq!(
            timer.with_command(|c| c.get_type().to_string()),
            Ok("CmdScroll".to_string())
        );

        timer.start(100, true);
        assert!(timer.is_running());
        timer.execute();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!timer.is_running());
    }
}
