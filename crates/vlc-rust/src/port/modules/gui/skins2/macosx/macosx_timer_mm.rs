//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_timer.mm`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/macosx/macosx_timer.mm` (and `macosx_timer.hpp`)
//! - Copyright (C) 2026 the VideoLAN team
//! - Author: Fletcher Holt
//! - License: GPL-2.0-or-later (VLC skins2 module; MediaStrike port preserves
//!   upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! Implements the macOS `OSTimer` backend (`MacOSXTimer`) backed by a
//! deterministic pure-Rust `MainRunLoop` / `NSTimer` model (`NSRunLoopCommonModes`),
//! preserving delay clamping (`max(delay, 1)` ms), one-shot vs repeating
//! scheduling, automatic invalidation on restart/stop/drop, and command execution.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Minimum timer interval enforced by `MacOSXTimer::start` (`std::max(delay, 1)` ms).
pub const MIN_TIMER_DELAY_MS: i32 = 1;

/// Run-loop mode matching Cocoa `NSRunLoop` modes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RunLoopMode {
    Default,
    #[default]
    CommonModes,
}

/// Abstract skins2 command interface corresponding to `CmdGeneric`.
pub trait CmdGeneric: Send + Sync {
    /// Execute the command action.
    fn execute(&self);

    /// Return the command type identifier.
    fn cmd_type(&self) -> &str {
        ""
    }

    /// Whether this command may be coalesced/removed during queue reductions.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Abstract OS-specific timer interface corresponding to `OSTimer`.
pub trait OsTimer {
    /// (Re)start the timer with the given delay in milliseconds.
    /// If `one_shot` is true, stop/invalidate after the first execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop and invalidate the timer.
    fn stop(&mut self);
}

/// Scheduled `NSTimer` entry tracked inside `MainRunLoop`.
#[derive(Clone)]
pub struct ScheduledTimer {
    pub id: u64,
    pub intf_id: u64,
    pub interval_ms: i32,
    pub interval_ticks: VlcTick,
    pub interval_secs: f64,
    pub repeats: bool,
    pub mode: RunLoopMode,
    pub valid: bool,
    pub next_fire_tick: VlcTick,
    pub fire_count: u64,
    command: Arc<dyn CmdGeneric>,
}

impl std::fmt::Debug for ScheduledTimer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScheduledTimer")
            .field("id", &self.id)
            .field("intf_id", &self.intf_id)
            .field("interval_ms", &self.interval_ms)
            .field("interval_ticks", &self.interval_ticks)
            .field("interval_secs", &self.interval_secs)
            .field("repeats", &self.repeats)
            .field("mode", &self.mode)
            .field("valid", &self.valid)
            .field("next_fire_tick", &self.next_fire_tick)
            .field("fire_count", &self.fire_count)
            .field("cmd_type", &self.command.cmd_type())
            .finish()
    }
}

/// Pure-Rust representation of `[[NSRunLoop mainRunLoop] addTimer:forMode:]`.
#[derive(Debug)]
pub struct MainRunLoop {
    current_tick: VlcTick,
    next_timer_id: u64,
    timers: BTreeMap<u64, ScheduledTimer>,
}

impl Default for MainRunLoop {
    fn default() -> Self {
        Self::new(VLC_TICK_0)
    }
}

impl MainRunLoop {
    /// Create a run loop starting at `initial_tick`.
    pub fn new(initial_tick: VlcTick) -> Self {
        let current_tick = if initial_tick < VLC_TICK_0 {
            VLC_TICK_0
        } else {
            initial_tick
        };
        Self {
            current_tick,
            next_timer_id: 1,
            timers: BTreeMap::new(),
        }
    }

    /// Current logical tick of the run loop.
    pub fn current_tick(&self) -> VlcTick {
        self.current_tick
    }

    /// Number of currently scheduled valid timers.
    pub fn active_timer_count(&self) -> usize {
        self.timers.values().filter(|t| t.valid).count()
    }

    /// Inspect a scheduled timer by ID.
    pub fn get_timer(&self, timer_id: u64) -> Option<&ScheduledTimer> {
        self.timers.get(&timer_id)
    }

    /// Check whether a timer ID is currently scheduled and valid.
    pub fn is_timer_valid(&self, timer_id: u64) -> bool {
        self.timers.get(&timer_id).is_some_and(|t| t.valid)
    }

    /// Earliest next-fire tick among all active valid timers.
    pub fn next_deadline(&self) -> Option<VlcTick> {
        self.timers
            .values()
            .filter(|t| t.valid)
            .map(|t| t.next_fire_tick)
            .min()
    }

    /// Schedule a timer in the run loop, returning its unique timer ID.
    pub fn add_timer(
        &mut self,
        intf_id: u64,
        delay_ms: i32,
        one_shot: bool,
        mode: RunLoopMode,
        command: Arc<dyn CmdGeneric>,
    ) -> u64 {
        let clamped_ms = clamp_timer_delay_ms(delay_ms);
        let interval_ticks = vlc_tick_from_ms(i64::from(clamped_ms));
        let interval_secs = f64::from(clamped_ms) / 1000.0;
        let id = self.next_timer_id;
        self.next_timer_id = self.next_timer_id.saturating_add(1);

        let timer = ScheduledTimer {
            id,
            intf_id,
            interval_ms: clamped_ms,
            interval_ticks,
            interval_secs,
            repeats: !one_shot,
            mode,
            valid: true,
            next_fire_tick: self.current_tick.saturating_add(interval_ticks),
            fire_count: 0,
            command,
        };
        self.timers.insert(id, timer);
        id
    }

    /// Invalidate and remove a timer (`[m_pTimer invalidate]`).
    pub fn invalidate_timer(&mut self, timer_id: u64) -> bool {
        if let Some(mut timer) = self.timers.remove(&timer_id) {
            timer.valid = false;
            true
        } else {
            false
        }
    }

    /// Advance to `now_tick` and pop the earliest due timer command (if any).
    ///
    /// One-shot timers are invalidated and removed before returning; repeating
    /// timers remain scheduled and advance their `next_fire_tick` by one
    /// interval. Returning the `Arc<dyn CmdGeneric>` lets callers invoke
    /// `execute()` outside the run-loop lock to avoid re-entrancy deadlocks.
    pub fn pop_next_due(&mut self, max_tick: VlcTick) -> Option<(u64, Arc<dyn CmdGeneric>)> {
        if max_tick > self.current_tick {
            self.current_tick = max_tick;
        }

        let due_id = self
            .timers
            .values()
            .filter(|t| t.valid && t.next_fire_tick <= self.current_tick)
            .min_by_key(|t| (t.next_fire_tick, t.id))
            .map(|t| t.id)?;

        let is_repeating = self.timers.get(&due_id).is_some_and(|t| t.repeats);
        if is_repeating {
            let timer = self.timers.get_mut(&due_id)?;
            timer.fire_count = timer.fire_count.saturating_add(1);
            timer.next_fire_tick = timer.next_fire_tick.saturating_add(timer.interval_ticks);
            Some((due_id, Arc::clone(&timer.command)))
        } else {
            let mut timer = self.timers.remove(&due_id)?;
            timer.valid = false;
            timer.fire_count = timer.fire_count.saturating_add(1);
            Some((due_id, timer.command))
        }
    }

    /// Collect all timers currently due at `now_tick` in a single pass.
    pub fn collect_due_at(&mut self, now_tick: VlcTick) -> Vec<Arc<dyn CmdGeneric>> {
        if now_tick > self.current_tick {
            self.current_tick = now_tick;
        }

        let mut due_ids: Vec<(VlcTick, u64)> = self
            .timers
            .values()
            .filter(|t| t.valid && t.next_fire_tick <= self.current_tick)
            .map(|t| (t.next_fire_tick, t.id))
            .collect();
        due_ids.sort_unstable();

        let mut commands = Vec::with_capacity(due_ids.len());
        for (_, id) in due_ids {
            if let Some(timer) = self.timers.get(&id) {
                if timer.repeats {
                    if let Some(t) = self.timers.get_mut(&id) {
                        t.fire_count = t.fire_count.saturating_add(1);
                        t.next_fire_tick = t.next_fire_tick.saturating_add(t.interval_ticks);
                        commands.push(Arc::clone(&t.command));
                    }
                } else if let Some(mut t) = self.timers.remove(&id) {
                    t.valid = false;
                    t.fire_count = t.fire_count.saturating_add(1);
                    commands.push(t.command);
                }
            }
        }
        commands
    }
}

/// Clamp delay in milliseconds matching `std::max(delay, 1)` in `macosx_timer.mm`.
#[inline]
pub const fn clamp_timer_delay_ms(delay_ms: i32) -> i32 {
    if delay_ms < MIN_TIMER_DELAY_MS {
        MIN_TIMER_DELAY_MS
    } else {
        delay_ms
    }
}

/// Convert delay in milliseconds to `NSTimeInterval` seconds matching
/// `std::max(delay, 1) / 1000.` in `macosx_timer.mm`.
#[inline]
pub fn timer_interval_secs(delay_ms: i32) -> f64 {
    f64::from(clamp_timer_delay_ms(delay_ms)) / 1000.0
}

/// macOS-specific skins2 timer (`MacOSXTimer` in `macosx_timer.mm`).
pub struct MacOSXTimer {
    intf_id: u64,
    command: Arc<dyn CmdGeneric>,
    run_loop: Arc<Mutex<MainRunLoop>>,
    timer_id: Option<u64>,
}

impl std::fmt::Debug for MacOSXTimer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacOSXTimer")
            .field("intf_id", &self.intf_id)
            .field("cmd_type", &self.command.cmd_type())
            .field("timer_id", &self.timer_id)
            .finish()
    }
}

impl MacOSXTimer {
    /// Construct a `MacOSXTimer` bound to an interface ID, command, and run loop.
    pub fn new(
        intf_id: u64,
        command: Arc<dyn CmdGeneric>,
        run_loop: Arc<Mutex<MainRunLoop>>,
    ) -> Self {
        Self {
            intf_id,
            command,
            run_loop,
            timer_id: None,
        }
    }

    /// Construct a `MacOSXTimer` with its own isolated `MainRunLoop`.
    pub fn with_standalone_loop(intf_id: u64, command: Arc<dyn CmdGeneric>) -> Self {
        Self::new(intf_id, command, Arc::new(Mutex::new(MainRunLoop::default())))
    }

    /// Return the owning interface identifier (`pIntf`).
    pub fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Return the command associated with this timer (`m_rCommand`).
    pub fn command(&self) -> &Arc<dyn CmdGeneric> {
        &self.command
    }

    /// Return the shared run loop handle.
    pub fn run_loop(&self) -> &Arc<Mutex<MainRunLoop>> {
        &self.run_loop
    }

    /// Return the currently active timer ID, if scheduled (`m_pTimer != nil`).
    pub fn active_timer_id(&self) -> Option<u64> {
        self.timer_id.filter(|id| {
            self.run_loop
                .lock()
                .map(|rl| rl.is_timer_valid(*id))
                .unwrap_or(false)
        })
    }

    /// Whether the underlying timer is currently active and valid.
    pub fn is_active(&self) -> bool {
        self.active_timer_id().is_some()
    }

    /// Dispatch all due timers up to `target_tick` in chronological order,
    /// executing commands outside the run-loop lock.
    pub fn run_loop_until(
        run_loop: &Mutex<MainRunLoop>,
        target_tick: VlcTick,
        max_dispatches: usize,
    ) -> VlcResult<usize> {
        let mut executed = 0usize;
        while executed < max_dispatches {
            let next = {
                let mut guard = run_loop
                    .lock()
                    .map_err(|_| VlcError::Generic("run loop mutex poisoned".to_string()))?;
                guard.pop_next_due(target_tick)
            };
            let Some((_, cmd)) = next else {
                break;
            };
            cmd.execute();
            executed += 1;
        }
        Ok(executed)
    }

    /// Single-pass dispatch of all timers due at `now_tick`.
    pub fn dispatch_due_at(
        run_loop: &Mutex<MainRunLoop>,
        now_tick: VlcTick,
    ) -> VlcResult<usize> {
        let commands = {
            let mut guard = run_loop
                .lock()
                .map_err(|_| VlcError::Generic("run loop mutex poisoned".to_string()))?;
            guard.collect_due_at(now_tick)
        };
        let count = commands.len();
        for cmd in commands {
            cmd.execute();
        }
        Ok(count)
    }
}

impl OsTimer for MacOSXTimer {
    /// Port of `MacOSXTimer::start(int delay, bool oneShot)`.
    ///
    /// Stops any active timer, clamps `delay_ms` to at least 1 ms, and
    /// schedules a new timer on `NSRunLoopCommonModes` with `repeats = !one_shot`.
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        self.stop();

        if let Ok(mut guard) = self.run_loop.lock() {
            let id = guard.add_timer(
                self.intf_id,
                delay_ms,
                one_shot,
                RunLoopMode::CommonModes,
                Arc::clone(&self.command),
            );
            self.timer_id = Some(id);
        }
    }

    /// Port of `MacOSXTimer::stop()`.
    ///
    /// Invalidates `m_pTimer` and resets the handle to `None` (`nil`).
    fn stop(&mut self) {
        if let Some(id) = self.timer_id.take() {
            if let Ok(mut guard) = self.run_loop.lock() {
                guard.invalidate_timer(id);
            }
        }
    }
}

impl Drop for MacOSXTimer {
    /// Port of `MacOSXTimer::~MacOSXTimer() { stop(); }`.
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingCmd {
        hits: Arc<AtomicUsize>,
    }

    impl CmdGeneric for CountingCmd {
        fn execute(&self) {
            self.hits.fetch_add(1, Ordering::SeqCst);
        }

        fn cmd_type(&self) -> &str {
            "CountingCmd"
        }
    }

    #[test]
    fn delay_clamping_matches_upstream() {
        assert_eq!(clamp_timer_delay_ms(-50), 1);
        assert_eq!(clamp_timer_delay_ms(0), 1);
        assert_eq!(clamp_timer_delay_ms(1), 1);
        assert_eq!(clamp_timer_delay_ms(250), 250);

        assert!((timer_interval_secs(0) - 0.001).abs() < f64::EPSILON);
        assert!((timer_interval_secs(250) - 0.25).abs() < f64::EPSILON);
    }

    #[test]
    fn one_shot_fires_once_and_invalidates() {
        let run_loop = Arc::new(Mutex::new(MainRunLoop::new(VLC_TICK_0)));
        let hits = Arc::new(AtomicUsize::new(0));
        let cmd = Arc::new(CountingCmd {
            hits: Arc::clone(&hits),
        });

        let mut timer = MacOSXTimer::new(42, cmd, Arc::clone(&run_loop));
        timer.start(10, true);
        assert!(timer.is_active());

        let tid = timer.active_timer_id().unwrap();
        {
            let rl = run_loop.lock().unwrap();
            let entry = rl.get_timer(tid).unwrap();
            assert_eq!(entry.mode, RunLoopMode::CommonModes);
            assert!(!entry.repeats);
            assert_eq!(entry.interval_ms, 10);
        }

        let before = VLC_TICK_0 + vlc_tick_from_ms(9);
        assert_eq!(MacOSXTimer::run_loop_until(&run_loop, before, 16).unwrap(), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 0);

        let after = VLC_TICK_0 + vlc_tick_from_ms(25);
        assert_eq!(MacOSXTimer::run_loop_until(&run_loop, after, 16).unwrap(), 1);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!timer.is_active());
    }

    #[test]
    fn repeating_timer_fires_multiple_times_until_stopped_or_dropped() {
        let run_loop = Arc::new(Mutex::new(MainRunLoop::new(VLC_TICK_0)));
        let hits = Arc::new(AtomicUsize::new(0));
        let cmd = Arc::new(CountingCmd {
            hits: Arc::clone(&hits),
        });

        {
            let mut timer = MacOSXTimer::new(7, cmd, Arc::clone(&run_loop));
            timer.start(10, false);

            let t35 = VLC_TICK_0 + vlc_tick_from_ms(35);
            let fired = MacOSXTimer::run_loop_until(&run_loop, t35, 32).unwrap();
            assert_eq!(fired, 3);
            assert_eq!(hits.load(Ordering::SeqCst), 3);
            assert!(timer.is_active());

            // Restarting replaces the previous timer with a new interval.
            timer.start(20, false);
            assert!(timer.is_active());
            assert_eq!(run_loop.lock().unwrap().active_timer_count(), 1);
        }

        // Drop must call stop() and invalidate the timer in the run loop.
        assert_eq!(run_loop.lock().unwrap().active_timer_count(), 0);
        let t100 = VLC_TICK_0 + vlc_tick_from_ms(100);
        assert_eq!(MacOSXTimer::run_loop_until(&run_loop, t100, 16).unwrap(), 0);
        assert_eq!(hits.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn reentrant_stop_inside_command_does_not_deadlock() {
        struct SelfStoppingCmd {
            run_loop: Arc<Mutex<MainRunLoop>>,
            target_id: Arc<Mutex<Option<u64>>>,
            hits: Arc<AtomicUsize>,
        }

        impl CmdGeneric for SelfStoppingCmd {
            fn execute(&self) {
                self.hits.fetch_add(1, Ordering::SeqCst);
                if let Some(id) = *self.target_id.lock().unwrap() {
                    self.run_loop.lock().unwrap().invalidate_timer(id);
                }
            }
        }

        let run_loop = Arc::new(Mutex::new(MainRunLoop::new(VLC_TICK_0)));
        let target_id = Arc::new(Mutex::new(None));
        let hits = Arc::new(AtomicUsize::new(0));
        let cmd = Arc::new(SelfStoppingCmd {
            run_loop: Arc::clone(&run_loop),
            target_id: Arc::clone(&target_id),
            hits: Arc::clone(&hits),
        });

        let mut timer = MacOSXTimer::new(1, cmd, Arc::clone(&run_loop));
        timer.start(0, false);
        *target_id.lock().unwrap() = timer.active_timer_id();

        let t10 = VLC_TICK_0 + vlc_tick_from_ms(10);
        let fired = MacOSXTimer::run_loop_until(&run_loop, t10, 16).unwrap();
        assert_eq!(fired, 1);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(!timer.is_active());
    }
}
