//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/xdg.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/misc/inhibit/xdg.c` (`xdg-screensaver.c`)
//! - Copyright (C) 2008 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements XDG screen saver inhibition by arming a 30-second periodic timer
//! whenever `VLC_INHIBIT_DISPLAY` is requested and executing `xdg-screensaver reset`.

use std::fmt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Module short name (`set_shortname("XDG-screensaver")`).
pub const MODULE_SHORTNAME: &str = "XDG-screensaver";
/// Module description (`set_description("XDG screen saver inhibition")`).
pub const MODULE_DESCRIPTION: &str = "XDG screen saver inhibition";
/// Module capability (`set_capability("inhibit", 10)`).
pub const MODULE_CAPABILITY: &str = "inhibit";
/// Module capability score/priority.
pub const MODULE_SCORE: i32 = 10;
/// Module subcategory (`SUBCAT_ADVANCED_MISC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_ADVANCED_MISC";

/// No inhibition (`VLC_INHIBIT_NONE`).
pub const VLC_INHIBIT_NONE: u32 = 0;
/// Processor is in use - do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// Display is in use - do not blank/lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// Audio playback inhibition flags (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// Video playback inhibition flags (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Timer disarm value (`VLC_TIMER_DISARM`).
pub const VLC_TIMER_DISARM: VlcTick = 0;
/// Single-shot timer interval (`VLC_TIMER_FIRE_ONCE`).
pub const VLC_TIMER_FIRE_ONCE: VlcTick = 0;

/// Interval in seconds between `xdg-screensaver reset` calls.
pub const XDG_RESET_INTERVAL_SECS: i64 = 30;
/// Interval in VLC ticks (`VLC_TICK_FROM_SEC(30)`).
pub const XDG_RESET_INTERVAL: VlcTick = vlc_tick_from_sec(XDG_RESET_INTERVAL_SECS);

/// Executable invoked by the timer callback.
pub const XDG_SCREENSAVER_PROGRAM: &str = "xdg-screensaver";
/// Arguments passed to `xdg-screensaver`.
pub const XDG_SCREENSAVER_ARGS: [&str; 1] = ["reset"];

const MAX_RETAINED_WARNINGS: usize = 64;

/// Bitmask wrapper for `vlc_inhibit_flags`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct InhibitMask(pub u32);

impl InhibitMask {
    pub const NONE: Self = Self(VLC_INHIBIT_NONE);
    pub const SUSPEND: Self = Self(VLC_INHIBIT_SUSPEND);
    pub const DISPLAY: Self = Self(VLC_INHIBIT_DISPLAY);
    pub const AUDIO: Self = Self(VLC_INHIBIT_AUDIO);
    pub const VIDEO: Self = Self(VLC_INHIBIT_VIDEO);

    /// Wraps raw inhibition flag bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw inhibition flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if display blanking/locking inhibition is requested.
    pub const fn contains_display(self) -> bool {
        (self.0 & VLC_INHIBIT_DISPLAY) != 0
    }

    /// Returns `true` if system suspend inhibition is requested.
    pub const fn contains_suspend(self) -> bool {
        (self.0 & VLC_INHIBIT_SUSPEND) != 0
    }
}

/// Parameters passed to `vlc_timer_schedule(timer, absolute, value, interval)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimerSchedule {
    pub absolute: bool,
    pub value: VlcTick,
    pub interval: VlcTick,
}

impl TimerSchedule {
    /// Returns `true` when the timer is disarmed (`value == VLC_TIMER_DISARM`).
    pub const fn is_disarmed(self) -> bool {
        self.value == VLC_TIMER_DISARM
    }

    /// Converts the initial delay tick count into a `Duration` when armed.
    pub fn value_duration(self) -> Option<Duration> {
        tick_to_duration(self.value)
    }

    /// Converts the repetition interval tick count into a `Duration` when periodic.
    pub fn interval_duration(self) -> Option<Duration> {
        tick_to_duration(self.interval)
    }
}

/// Converts a positive `VlcTick` (microseconds) to `Duration`.
pub fn tick_to_duration(tick: VlcTick) -> Option<Duration> {
    if tick <= 0 {
        None
    } else {
        Some(Duration::from_micros(tick as u64))
    }
}

/// Computes the `vlc_timer_schedule` configuration for `Inhibit(ih, mask)`.
///
/// Matches upstream `xdg.c`:
/// - `suspend = (mask & VLC_INHIBIT_DISPLAY) != 0`
/// - `delay = suspend ? VLC_TICK_FROM_SEC(30) : VLC_TIMER_DISARM`
/// - `vlc_timer_schedule(timer, false, delay, delay)`
pub const fn compute_inhibit_schedule(mask: u32) -> TimerSchedule {
    let suspend = (mask & VLC_INHIBIT_DISPLAY) != 0;
    let delay = if suspend {
        XDG_RESET_INTERVAL
    } else {
        VLC_TIMER_DISARM
    };
    TimerSchedule {
        absolute: false,
        value: delay,
        interval: delay,
    }
}

/// Process spawner/waiter abstraction mirroring `vlc_spawnp` + `vlc_waitpid`.
pub trait CommandRunner: Send + Sync {
    /// Spawns `program` with `args` and waits for completion, returning the exit code.
    fn spawn_and_wait(&self, program: &str, args: &[&str]) -> VlcResult<i32>;
}

/// Standard OS process runner backed by `std::process::Command`.
#[derive(Debug, Default, Copy, Clone)]
pub struct StdCommandRunner;

impl CommandRunner for StdCommandRunner {
    fn spawn_and_wait(&self, program: &str, args: &[&str]) -> VlcResult<i32> {
        // Upstream redirects stdin from null (-1) and stdout/stderr to stderr.
        // In safe std Rust, send stdin/stdout to null and inherit stderr.
        let status = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .status()
            .map_err(|err| VlcError::Io(err.to_string()))?;

        Ok(status.code().unwrap_or(-1))
    }
}

#[derive(Debug, Default)]
struct TimerState {
    stopped: bool,
    last_mask: u32,
    schedule: TimerSchedule,
    next_fire: Option<Instant>,
    fire_count: u64,
    warnings: Vec<String>,
}

struct TimerShared {
    state: Mutex<TimerState>,
    cv: Condvar,
    runner: Arc<dyn CommandRunner>,
}

/// Active XDG screen saver inhibition instance (`vlc_inhibit_t` + `vlc_timer_t`).
pub struct XdgInhibit {
    shared: Arc<TimerShared>,
    thread: Option<JoinHandle<()>>,
}

impl fmt::Debug for XdgInhibit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        f.debug_struct("XdgInhibit")
            .field("last_mask", &guard.last_mask)
            .field("schedule", &guard.schedule)
            .field("fire_count", &guard.fire_count)
            .field("stopped", &guard.stopped)
            .finish()
    }
}

impl XdgInhibit {
    /// Opens the XDG screen saver inhibitor (`Open`) using `StdCommandRunner`.
    pub fn open() -> VlcResult<Self> {
        Self::open_with_runner(Arc::new(StdCommandRunner))
    }

    /// Opens the XDG screen saver inhibitor with an explicit `CommandRunner`.
    pub fn open_with_runner(runner: Arc<dyn CommandRunner>) -> VlcResult<Self> {
        let shared = Arc::new(TimerShared {
            state: Mutex::new(TimerState::default()),
            cv: Condvar::new(),
            runner,
        });

        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("vlc-xdg-inhibit".to_string())
            .spawn(move || timer_loop(thread_shared))
            .map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            shared,
            thread: Some(handle),
        })
    }

    /// Updates screen saver inhibition flags (`Inhibit`).
    pub fn inhibit(&self, mask: u32) {
        let schedule = compute_inhibit_schedule(mask);
        let now = Instant::now();
        {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if guard.stopped {
                return;
            }
            guard.last_mask = mask;
            guard.schedule = schedule;
            guard.next_fire = schedule.value_duration().map(|delay| now + delay);
        }
        self.shared.cv.notify_all();
    }

    /// Typed convenience wrapper around [`Self::inhibit`].
    pub fn inhibit_mask(&self, mask: InhibitMask) {
        self.inhibit(mask.bits());
    }

    /// Executes the timer callback once synchronously (`Timer`).
    pub fn trigger_once(&self) -> VlcResult<i32> {
        run_timer_callback(&self.shared)
    }

    /// Returns the most recently scheduled timer parameters.
    pub fn schedule(&self) -> TimerSchedule {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.schedule
    }

    /// Returns the most recently applied inhibition bitmask.
    pub fn last_mask(&self) -> u32 {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.last_mask
    }

    /// Returns the number of times the timer callback has executed.
    pub fn fire_count(&self) -> u64 {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.fire_count
    }

    /// Returns retained warning messages emitted when spawning `xdg-screensaver` failed.
    pub fn warnings(&self) -> Vec<String> {
        let guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.warnings.clone()
    }

    /// Closes and destroys the inhibitor timer (`Close`).
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.stopped = true;
            guard.next_fire = None;
            guard.schedule = TimerSchedule {
                absolute: false,
                value: VLC_TIMER_DISARM,
                interval: VLC_TIMER_DISARM,
            };
        }
        self.shared.cv.notify_all();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for XdgInhibit {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn timer_loop(shared: Arc<TimerShared>) {
    loop {
        {
            let mut guard = match shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            loop {
                if guard.stopped {
                    return;
                }
                match guard.next_fire {
                    None => {
                        guard = match shared.cv.wait(guard) {
                            Ok(g) => g,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                    }
                    Some(deadline) => {
                        let now = Instant::now();
                        if now >= deadline {
                            guard.next_fire =
                                guard.schedule.interval_duration().map(|iv| now + iv);
                            break;
                        }
                        let remaining = deadline.saturating_duration_since(now);
                        let (next_guard, _) = match shared.cv.wait_timeout(guard, remaining) {
                            Ok(res) => res,
                            Err(poisoned) => poisoned.into_inner(),
                        };
                        guard = next_guard;
                    }
                }
            }
        }

        let _ = run_timer_callback(&shared);
    }
}

fn run_timer_callback(shared: &TimerShared) -> VlcResult<i32> {
    let result = shared
        .runner
        .spawn_and_wait(XDG_SCREENSAVER_PROGRAM, &XDG_SCREENSAVER_ARGS);

    let mut guard = match shared.state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.fire_count = guard.fire_count.saturating_add(1);
    if let Err(ref err) = result {
        if guard.warnings.len() >= MAX_RETAINED_WARNINGS {
            guard.warnings.remove(0);
        }
        guard
            .warnings
            .push(format!("error starting xdg-screensaver: {err}"));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRunner {
        calls: Mutex<Vec<(String, Vec<String>)>>,
        result: Mutex<VlcResult<i32>>,
    }

    impl MockRunner {
        fn ok(code: i32) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                result: Mutex::new(Ok(code)),
            }
        }

        fn err(error: VlcError) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                result: Mutex::new(Err(error)),
            }
        }

        fn recorded_calls(&self) -> Vec<(String, Vec<String>)> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl CommandRunner for MockRunner {
        fn spawn_and_wait(&self, program: &str, args: &[&str]) -> VlcResult<i32> {
            self.calls.lock().unwrap().push((
                program.to_string(),
                args.iter().map(|s| (*s).to_string()).collect(),
            ));
            self.result.lock().unwrap().clone()
        }
    }

    #[test]
    fn schedule_reflects_display_flag_only() {
        let none = compute_inhibit_schedule(VLC_INHIBIT_NONE);
        assert!(none.is_disarmed());
        assert!(!none.absolute);
        assert_eq!(none.value, VLC_TIMER_DISARM);
        assert_eq!(none.interval, VLC_TIMER_DISARM);

        let audio_only = compute_inhibit_schedule(VLC_INHIBIT_AUDIO);
        assert!(audio_only.is_disarmed());

        let display = compute_inhibit_schedule(VLC_INHIBIT_DISPLAY);
        assert!(!display.is_disarmed());
        assert!(!display.absolute);
        assert_eq!(display.value, vlc_tick_from_sec(30));
        assert_eq!(display.interval, vlc_tick_from_sec(30));
        assert_eq!(display.value_duration(), Some(Duration::from_secs(30)));

        let video = compute_inhibit_schedule(VLC_INHIBIT_VIDEO);
        assert_eq!(video, display);
    }

    #[test]
    fn inhibit_arms_and_disarms_timer_state() {
        let runner = Arc::new(MockRunner::ok(0));
        let ih = XdgInhibit::open_with_runner(runner).expect("open should succeed");

        assert!(ih.schedule().is_disarmed());
        assert_eq!(ih.last_mask(), VLC_INHIBIT_NONE);

        ih.inhibit_mask(InhibitMask::VIDEO);
        assert!(!ih.schedule().is_disarmed());
        assert_eq!(ih.schedule().value, XDG_RESET_INTERVAL);
        assert_eq!(ih.last_mask(), VLC_INHIBIT_VIDEO);

        ih.inhibit(VLC_INHIBIT_SUSPEND);
        assert!(ih.schedule().is_disarmed());
        assert_eq!(ih.last_mask(), VLC_INHIBIT_SUSPEND);

        ih.close();
    }

    #[test]
    fn timer_callback_runs_xdg_screensaver_reset() {
        let runner = Arc::new(MockRunner::ok(0));
        let ih = XdgInhibit::open_with_runner(Arc::clone(&runner) as Arc<dyn CommandRunner>)
            .expect("open should succeed");

        let code = ih.trigger_once().expect("mock spawn should succeed");
        assert_eq!(code, 0);
        assert_eq!(ih.fire_count(), 1);
        assert!(ih.warnings().is_empty());
        assert_eq!(
            runner.recorded_calls(),
            vec![("xdg-screensaver".to_string(), vec!["reset".to_string()])]
        );

        ih.close();
    }

    #[test]
    fn timer_callback_records_warning_on_spawn_failure() {
        let runner = Arc::new(MockRunner::err(VlcError::Io("spawn failed".to_string())));
        let ih = XdgInhibit::open_with_runner(runner).expect("open should succeed");

        let err = ih.trigger_once().unwrap_err();
        assert_eq!(err, VlcError::Io("spawn failed".to_string()));
        assert_eq!(ih.fire_count(), 1);

        let warnings = ih.warnings();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("error starting xdg-screensaver:"));
        assert!(warnings[0].contains("spawn failed"));

        ih.close();
    }
}
