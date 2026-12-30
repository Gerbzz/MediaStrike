//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_timer.hpp`.
//!
//! Original C++ header:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`).
//!
//! Defines the base interface (`OsTimer`) for OS-specific skins2 timers
//! inheriting from `SkinObject`, plus a deterministic tick-driven timer state
//! machine (`SkinTimerState`) implementing the `(Re)start` / `stop` /
//! `oneShot` contract using VLC's microsecond tick primitives.

use crate::prelude::*;

/// Minimal pure-Rust representation of `SkinObject` from `skin_common.hpp`,
/// associating each skins2 object with its owning interface handle ID.
pub trait SkinObject {
    /// Returns the owning `intf_thread_t` identifier (`SkinObject::getIntf()`).
    fn get_intf(&self) -> u64;
}

/// Timer repetition mode corresponding to `OSTimer::start(int delay, bool oneShot)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TimerMode {
    /// Repeat periodically until `stop()` is called (`oneShot == false`).
    #[default]
    Periodic,
    /// Stop automatically after the first callback execution (`oneShot == true`).
    OneShot,
}

impl TimerMode {
    /// Converts a C++ `oneShot` boolean into a `TimerMode`.
    pub const fn from_one_shot(one_shot: bool) -> Self {
        if one_shot {
            Self::OneShot
        } else {
            Self::Periodic
        }
    }

    /// Returns `true` when the timer should stop after its first execution.
    pub const fn is_one_shot(self) -> bool {
        matches!(self, Self::OneShot)
    }
}

/// Base trait for OS-specific skins2 timers (`class OSTimer : public SkinObject`).
pub trait OsTimer: SkinObject {
    /// (Re)start the timer with the given delay (in milliseconds).
    ///
    /// If `one_shot` is `true`, the timer stops after the first execution of
    /// its callback.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer.
    fn stop(&mut self);
}

/// Deterministic, tick-driven implementation of the `OsTimer` lifecycle contract.
///
/// Tracks the owning `SkinObject` interface ID, active state, delay in both
/// milliseconds and `VlcTick` microseconds, `oneShot` mode, and firing count
/// without OS threads or blocking waits.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinTimerState {
    intf_id: u64,
    active: bool,
    delay_ms: i32,
    delay_ticks: VlcTick,
    mode: TimerMode,
    anchor_tick: VlcTick,
    next_deadline: VlcTick,
    fire_count: u64,
}

impl SkinTimerState {
    /// Constructs a stopped timer bound to `intf_id` (mirrors `OSTimer(intf_thread_t *pIntf)`).
    pub const fn new(intf_id: u64) -> Self {
        Self {
            intf_id,
            active: false,
            delay_ms: 0,
            delay_ticks: 0,
            mode: TimerMode::Periodic,
            anchor_tick: VLC_TICK_0,
            next_deadline: VLC_TICK_INVALID,
            fire_count: 0,
        }
    }

    /// Sets the current clock base (`VlcTick`) used when computing deadlines on `start()`.
    pub fn set_clock(&mut self, now: VlcTick) -> VlcResult<()> {
        if now == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "timer clock tick must not be VLC_TICK_INVALID".to_owned(),
            ));
        }
        self.anchor_tick = now;
        Ok(())
    }

    /// Validates and (re)starts the timer from `now` with `delay_ms` and `one_shot`.
    pub fn start_at(&mut self, now: VlcTick, delay_ms: i32, one_shot: bool) -> VlcResult<()> {
        if now == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "start tick must not be VLC_TICK_INVALID".to_owned(),
            ));
        }
        if delay_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "timer delay must be non-negative, got {delay_ms} ms"
            )));
        }
        self.anchor_tick = now;
        self.delay_ms = delay_ms;
        self.delay_ticks = vlc_tick_from_ms(i64::from(delay_ms));
        self.mode = TimerMode::from_one_shot(one_shot);
        self.next_deadline = now.saturating_add(self.delay_ticks);
        self.active = true;
        Ok(())
    }

    /// Advances the timer to `now` and returns `true` if a callback execution is due.
    ///
    /// Mirrors `OSTimer::start` semantics: if `oneShot` is `true`, the timer is
    /// stopped immediately after its first firing; otherwise its next deadline
    /// is rescheduled by `delay_ticks`.
    pub fn poll(&mut self, now: VlcTick) -> bool {
        if !self.active || now == VLC_TICK_INVALID || self.next_deadline == VLC_TICK_INVALID {
            return false;
        }
        self.anchor_tick = now;
        if now < self.next_deadline {
            return false;
        }

        self.fire_count = self.fire_count.saturating_add(1);
        if self.mode.is_one_shot() {
            self.stop();
        } else if self.delay_ticks > 0 {
            let elapsed = now.saturating_sub(self.next_deadline);
            let steps = elapsed / self.delay_ticks + 1;
            self.next_deadline = self
                .next_deadline
                .saturating_add(steps.saturating_mul(self.delay_ticks));
        } else {
            self.next_deadline = now;
        }
        true
    }

    /// Returns `true` if the timer is currently running.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the configured delay in milliseconds.
    pub const fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    /// Returns the configured delay converted to `VlcTick` microseconds.
    pub const fn delay_ticks(&self) -> VlcTick {
        self.delay_ticks
    }

    /// Returns the configured repetition mode.
    pub const fn mode(&self) -> TimerMode {
        self.mode
    }

    /// Returns the next scheduled deadline, or `VLC_TICK_INVALID` when stopped.
    pub const fn next_deadline(&self) -> VlcTick {
        self.next_deadline
    }

    /// Returns how many times the timer has fired since construction.
    pub const fn fire_count(&self) -> u64 {
        self.fire_count
    }
}

impl SkinObject for SkinTimerState {
    fn get_intf(&self) -> u64 {
        self.intf_id
    }
}

impl OsTimer for SkinTimerState {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        let clamped_ms = delay_ms.max(0);
        let anchor = if self.anchor_tick == VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            self.anchor_tick
        };
        self.delay_ms = clamped_ms;
        self.delay_ticks = vlc_tick_from_ms(i64::from(clamped_ms));
        self.mode = TimerMode::from_one_shot(one_shot);
        self.next_deadline = anchor.saturating_add(self.delay_ticks);
        self.active = true;
    }

    fn stop(&mut self) {
        self.active = false;
        self.next_deadline = VLC_TICK_INVALID;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_skin_object_intf() {
        let timer = SkinTimerState::new(42);
        assert_eq!(timer.get_intf(), 42);
        assert!(!timer.is_active());
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
        assert_eq!(timer.fire_count(), 0);
        assert_eq!(timer.mode(), TimerMode::Periodic);
    }

    #[test]
    fn one_shot_fires_once_and_stops() {
        let mut timer = SkinTimerState::new(7);
        timer.start(25, true);
        assert!(timer.is_active());
        assert_eq!(timer.mode(), TimerMode::OneShot);
        assert_eq!(ms_from_vlc_tick(timer.delay_ticks()), 25);

        let before = VLC_TICK_0 + vlc_tick_from_ms(24);
        assert!(!timer.poll(before));
        assert!(timer.is_active());
        assert_eq!(timer.fire_count(), 0);

        let at_deadline = VLC_TICK_0 + vlc_tick_from_ms(25);
        assert!(timer.poll(at_deadline));
        assert!(!timer.is_active());
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
        assert_eq!(timer.fire_count(), 1);

        assert!(!timer.poll(at_deadline + vlc_tick_from_ms(100)));
        assert_eq!(timer.fire_count(), 1);
    }

    #[test]
    fn periodic_timer_rearms_and_supports_restart_and_stop() {
        let mut timer = SkinTimerState::new(99);
        assert!(timer.start_at(VLC_TICK_0, 10, false).is_ok());
        assert!(timer.is_active());
        assert_eq!(timer.mode(), TimerMode::Periodic);

        let t1 = VLC_TICK_0 + vlc_tick_from_ms(10);
        assert!(timer.poll(t1));
        assert!(timer.is_active());
        assert_eq!(timer.fire_count(), 1);
        assert_eq!(timer.next_deadline(), VLC_TICK_0 + vlc_tick_from_ms(20));

        // Restarting updates delay and shifts the next deadline relative to current clock.
        timer.start(50, false);
        assert_eq!(timer.delay_ms(), 50);
        assert_eq!(timer.next_deadline(), t1 + vlc_tick_from_ms(50));

        timer.stop();
        assert!(!timer.is_active());
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
        assert!(!timer.poll(t1 + vlc_tick_from_ms(100)));
    }

    #[test]
    fn rejects_invalid_clock_and_negative_delay() {
        let mut timer = SkinTimerState::new(1);
        assert!(matches!(
            timer.set_clock(VLC_TICK_INVALID),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            timer.start_at(VLC_TICK_INVALID, 10, false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            timer.start_at(VLC_TICK_0, -5, true),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(!timer.is_active());
    }
}
