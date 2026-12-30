//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/win32/win32_timer.hpp`.
//!
//! Original C++ header:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (`GPL-2.0-or-later`).
//!
//! Defines the Win32-specific skins2 timer (`Win32Timer`), its base
//! `SkinObject` / `OsTimer` and `CmdGeneric` contracts, and a deterministic
//! `WM_TIMER` message queue model mirroring `SetTimer` / `KillTimer` and
//! `PeekMessage` cleanup on destruction.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Win32 `WM_TIMER` window message identifier (`0x0113`).
pub const WM_TIMER: u32 = 0x0113;

static NEXT_TIMER_ID: AtomicUsize = AtomicUsize::new(1);

fn allocate_timer_id() -> usize {
    loop {
        let id = NEXT_TIMER_ID.fetch_add(1, Ordering::Relaxed);
        if id != 0 {
            return id;
        }
    }
}

/// Pure-Rust representation of a Win32 `HWND` window handle.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Hwnd(pub usize);

impl Hwnd {
    /// Null window handle (`NULL` / `0`).
    pub const INVALID: Self = Self(0);

    /// Creates a window handle wrapper from a raw handle value.
    pub const fn new(raw: usize) -> Self {
        Self(raw)
    }

    /// Returns `true` if the window handle is null (`0`).
    pub const fn is_null(self) -> bool {
        self.0 == 0
    }

    /// Returns the underlying integer representation of the handle.
    pub const fn raw(self) -> usize {
        self.0
    }
}

/// Base interface matching `SkinObject` from `skin_common.hpp`.
pub trait SkinObject {
    /// Returns the owning `intf_thread_t` identifier (`SkinObject::getIntf()`).
    fn get_intf(&self) -> u64;
}

/// Base interface for OS-specific skins2 timers (`class OSTimer : public SkinObject`).
pub trait OsTimer: SkinObject {
    /// (Re)start the timer with the given delay (in milliseconds).
    ///
    /// If `one_shot` is `true`, stop it after the first execution of the callback.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer.
    fn stop(&mut self);
}

/// Generic skins2 command interface (`class CmdGeneric`).
pub trait CmdGeneric {
    /// Execute the command action (`CmdGeneric::execute()`).
    fn execute(&mut self);
}

/// Adapter wrapping a closure or function pointer as a `CmdGeneric` command.
#[derive(Debug, Clone)]
pub struct FnCommand<F>(pub F);

impl<F: FnMut()> CmdGeneric for FnCommand<F> {
    fn execute(&mut self) {
        (self.0)();
    }
}

/// Queued `WM_TIMER` message targeting a specific `(HWND, idEvent)` pair.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WmTimerMessage {
    pub hwnd: Hwnd,
    pub msg: u32,
    pub timer_id: usize,
    pub elapsed_tick: VlcTick,
}

/// Deterministic pure-Rust model of a Win32 thread message queue for `WM_TIMER`
/// dispatch and destructor queue purging (`PeekMessage(..., PM_REMOVE)`).
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct WmTimerQueue {
    pending: VecDeque<WmTimerMessage>,
}

impl WmTimerQueue {
    /// Creates an empty `WM_TIMER` queue.
    pub fn new() -> Self {
        Self {
            pending: VecDeque::new(),
        }
    }

    /// Posts a `WM_TIMER` message for `(hwnd, timer_id)` at `elapsed_tick`.
    pub fn post(&mut self, hwnd: Hwnd, timer_id: usize, elapsed_tick: VlcTick) {
        self.pending.push_back(WmTimerMessage {
            hwnd,
            msg: WM_TIMER,
            timer_id,
            elapsed_tick,
        });
    }

    /// Pops the oldest pending `WM_TIMER` message in FIFO order.
    pub fn pop(&mut self) -> Option<WmTimerMessage> {
        self.pending.pop_front()
    }

    /// Removes and returns the number of queued `WM_TIMER` messages matching
    /// `(hwnd, timer_id)`, preserving all other messages in order.
    pub fn purge_timer(&mut self, hwnd: Hwnd, timer_id: usize) -> usize {
        let before = self.pending.len();
        self.pending
            .retain(|entry| !(entry.msg == WM_TIMER && entry.hwnd == hwnd && entry.timer_id == timer_id));
        before - self.pending.len()
    }

    /// Returns the number of queued messages.
    pub fn len(&self) -> usize {
        self.pending.len()
    }

    /// Returns `true` if the queue contains no messages.
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Win32-specific skins2 timer (`class Win32Timer : public OSTimer`).
///
/// Mirrors the C++ fields (`m_rCommand`, `m_interval`, `m_oneShot`, `m_hWnd`)
/// and lifecycle (`start`, `stop`, `execute`) using VLC tick arithmetic without
/// OS threads or blocking waits.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Timer<C> {
    intf_id: u64,
    command: C,
    interval_ms: i32,
    interval_ticks: VlcTick,
    one_shot: bool,
    hwnd: Hwnd,
    timer_id: usize,
    active: bool,
    anchor_tick: VlcTick,
    next_deadline: VlcTick,
    execution_count: u64,
}

impl<C: CmdGeneric> Win32Timer<C> {
    /// Constructs a stopped `Win32Timer` bound to `intf_id`, `command`, and `hwnd`.
    ///
    /// Mirrors `Win32Timer::Win32Timer(intf_thread_t *pIntf, CmdGeneric &rCmd, HWND hWnd)`.
    pub fn new(intf_id: u64, command: C, hwnd: Hwnd) -> Self {
        Self {
            intf_id,
            command,
            interval_ms: 0,
            interval_ticks: 0,
            one_shot: false,
            hwnd,
            timer_id: allocate_timer_id(),
            active: false,
            anchor_tick: VLC_TICK_0,
            next_deadline: VLC_TICK_INVALID,
            execution_count: 0,
        }
    }

    /// Constructs a stopped `Win32Timer` with an explicit non-zero `timer_id`.
    pub fn with_timer_id(intf_id: u64, command: C, hwnd: Hwnd, timer_id: usize) -> VlcResult<Self> {
        if timer_id == 0 {
            return Err(VlcError::InvalidArg(
                "Win32 timer_id must be non-zero".to_owned(),
            ));
        }
        Ok(Self {
            intf_id,
            command,
            interval_ms: 0,
            interval_ticks: 0,
            one_shot: false,
            hwnd,
            timer_id,
            active: false,
            anchor_tick: VLC_TICK_0,
            next_deadline: VLC_TICK_INVALID,
            execution_count: 0,
        })
    }

    /// Updates the reference clock (`VlcTick`) used by `OsTimer::start()`.
    pub fn set_clock(&mut self, now: VlcTick) -> VlcResult<()> {
        if now == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "timer clock tick must not be VLC_TICK_INVALID".to_owned(),
            ));
        }
        self.anchor_tick = now;
        Ok(())
    }

    /// Validates `now` and `delay_ms`, then (re)starts the timer.
    pub fn start_checked(&mut self, now: VlcTick, delay_ms: i32, one_shot: bool) -> VlcResult<()> {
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
        self.interval_ms = delay_ms;
        self.interval_ticks = vlc_tick_from_ms(i64::from(delay_ms));
        self.one_shot = one_shot;
        self.next_deadline = now.saturating_add(self.interval_ticks);
        self.active = true;
        Ok(())
    }

    /// (Re)starts the timer with `delay_ms` (clamped to `>= 0`) and `one_shot`.
    ///
    /// Mirrors `Win32Timer::start(int delay, bool oneShot)`.
    pub fn start(&mut self, delay_ms: i32, one_shot: bool) {
        let clamped_ms = delay_ms.max(0);
        let anchor = if self.anchor_tick == VLC_TICK_INVALID {
            VLC_TICK_0
        } else {
            self.anchor_tick
        };
        self.interval_ms = clamped_ms;
        self.interval_ticks = vlc_tick_from_ms(i64::from(clamped_ms));
        self.one_shot = one_shot;
        self.next_deadline = anchor.saturating_add(self.interval_ticks);
        self.active = true;
    }

    /// Stops the timer (`KillTimer`), clearing the pending deadline.
    pub fn stop(&mut self) {
        self.active = false;
        self.next_deadline = VLC_TICK_INVALID;
    }

    /// Executes the bound command callback, then stops the timer if `m_oneShot` is set.
    ///
    /// Mirrors `Win32Timer::execute()`.
    pub fn execute(&mut self) {
        self.command.execute();
        self.execution_count = self.execution_count.saturating_add(1);
        if self.one_shot {
            self.stop();
        }
    }

    /// Advances the timer clock to `now`, executing the callback when due.
    ///
    /// Returns `true` if the timer fired at `now`.
    pub fn poll(&mut self, now: VlcTick) -> bool {
        if !self.is_due_at(now) {
            return false;
        }

        self.execute();
        if self.active {
            self.advance_periodic_deadline(now);
        }
        true
    }

    /// Evaluates the timer at `now` and enqueues a `WM_TIMER` message into `queue`
    /// if the deadline has been reached, rescheduling periodic timers.
    pub fn poll_into_queue(&mut self, now: VlcTick, queue: &mut WmTimerQueue) -> bool {
        if !self.is_due_at(now) {
            return false;
        }

        queue.post(self.hwnd, self.timer_id, now);
        if self.one_shot {
            self.stop();
        } else {
            self.advance_periodic_deadline(now);
        }
        true
    }

    /// Dispatches queued `WM_TIMER` messages matching `(self.hwnd, self.timer_id)`,
    /// preserving unrelated messages in `queue`. Stops dispatching if the timer
    /// becomes inactive (for example, in one-shot mode).
    pub fn dispatch_from_queue(&mut self, queue: &mut WmTimerQueue) -> usize {
        let mut dispatched = 0;
        let mut remaining = VecDeque::with_capacity(queue.len());
        while let Some(msg) = queue.pop() {
            if msg.msg == WM_TIMER && msg.hwnd == self.hwnd && msg.timer_id == self.timer_id {
                if self.active {
                    self.execute();
                    dispatched += 1;
                }
            } else {
                remaining.push_back(msg);
            }
        }
        queue.pending = remaining;
        dispatched
    }

    /// Stops the timer and discards any pending `WM_TIMER` messages for this timer
    /// from `queue`, mirroring `Win32Timer::~Win32Timer()`.
    pub fn destroy_in_queue(&mut self, queue: &mut WmTimerQueue) -> usize {
        self.stop();
        queue.purge_timer(self.hwnd, self.timer_id)
    }

    fn is_due_at(&mut self, now: VlcTick) -> bool {
        if !self.active || now == VLC_TICK_INVALID || self.next_deadline == VLC_TICK_INVALID {
            return false;
        }
        self.anchor_tick = now;
        now >= self.next_deadline
    }

    fn advance_periodic_deadline(&mut self, now: VlcTick) {
        if self.interval_ticks > 0 {
            let elapsed = now.saturating_sub(self.next_deadline);
            let steps = elapsed / self.interval_ticks + 1;
            self.next_deadline = self
                .next_deadline
                .saturating_add(steps.saturating_mul(self.interval_ticks));
        } else {
            self.next_deadline = now;
        }
    }
}

impl<C> Win32Timer<C> {
    /// Returns the owning `intf_thread_t` identifier.
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the attached window handle (`m_hWnd`).
    pub const fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Returns the timer identifier used as `SetTimer` `idEvent`.
    pub const fn timer_id(&self) -> usize {
        self.timer_id
    }

    /// Returns the configured interval in milliseconds (`m_interval`).
    pub const fn interval_ms(&self) -> i32 {
        self.interval_ms
    }

    /// Returns the configured interval in `VlcTick` microseconds.
    pub const fn interval_ticks(&self) -> VlcTick {
        self.interval_ticks
    }

    /// Returns `true` if configured in one-shot mode (`m_oneShot`).
    pub const fn is_one_shot(&self) -> bool {
        self.one_shot
    }

    /// Returns `true` if the timer is currently active.
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the next scheduled deadline, or `VLC_TICK_INVALID` when stopped.
    pub const fn next_deadline(&self) -> VlcTick {
        self.next_deadline
    }

    /// Returns how many times `execute()` has run on this timer.
    pub const fn execution_count(&self) -> u64 {
        self.execution_count
    }

    /// Returns a shared reference to the bound command (`m_rCommand`).
    pub const fn command(&self) -> &C {
        &self.command
    }

    /// Returns a mutable reference to the bound command (`m_rCommand`).
    pub fn command_mut(&mut self) -> &mut C {
        &mut self.command
    }

    /// Consumes the timer and returns the bound command.
    pub fn into_command(self) -> C {
        self.command
    }
}

impl<C> SkinObject for Win32Timer<C> {
    fn get_intf(&self) -> u64 {
        self.intf_id
    }
}

impl<C: CmdGeneric> OsTimer for Win32Timer<C> {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        Win32Timer::start(self, delay_ms, one_shot);
    }

    fn stop(&mut self) {
        Win32Timer::stop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct CountingCmd {
        runs: u32,
    }

    impl CmdGeneric for CountingCmd {
        fn execute(&mut self) {
            self.runs += 1;
        }
    }

    #[test]
    fn initial_state_and_skin_traits() {
        let hwnd = Hwnd::new(0x1234);
        let timer = Win32Timer::new(77, CountingCmd::default(), hwnd);

        assert_eq!(timer.get_intf(), 77);
        assert_eq!(timer.hwnd(), hwnd);
        assert!(!timer.hwnd().is_null());
        assert_ne!(timer.timer_id(), 0);
        assert!(!timer.is_active());
        assert!(!timer.is_one_shot());
        assert_eq!(timer.interval_ms(), 0);
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
        assert_eq!(timer.execution_count(), 0);
        assert_eq!(timer.command().runs, 0);
    }

    #[test]
    fn one_shot_execute_and_poll_stops_after_first_run() {
        let mut timer = Win32Timer::new(1, CountingCmd::default(), Hwnd::new(0xAA));
        assert!(timer.start_checked(VLC_TICK_0, 20, true).is_ok());
        assert!(timer.is_active());
        assert!(timer.is_one_shot());
        assert_eq!(ms_from_vlc_tick(timer.interval_ticks()), 20);

        let before = VLC_TICK_0 + vlc_tick_from_ms(19);
        assert!(!timer.poll(before));
        assert!(timer.is_active());
        assert_eq!(timer.command().runs, 0);

        let due = VLC_TICK_0 + vlc_tick_from_ms(20);
        assert!(timer.poll(due));
        assert!(!timer.is_active());
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
        assert_eq!(timer.execution_count(), 1);
        assert_eq!(timer.command().runs, 1);

        assert!(!timer.poll(due + vlc_tick_from_ms(100)));
        assert_eq!(timer.command().runs, 1);
    }

    #[test]
    fn periodic_timer_rearms_via_os_timer_trait() {
        let mut timer = Win32Timer::new(5, CountingCmd::default(), Hwnd::new(0xBB));
        OsTimer::start(&mut timer, 15, false);
        assert!(timer.is_active());
        assert!(!timer.is_one_shot());

        let t1 = VLC_TICK_0 + vlc_tick_from_ms(15);
        assert!(timer.poll(t1));
        assert!(timer.is_active());
        assert_eq!(timer.command().runs, 1);
        assert_eq!(timer.next_deadline(), VLC_TICK_0 + vlc_tick_from_ms(30));

        // Catch-up over two intervals should jump cleanly to the next future slot.
        let t_late = VLC_TICK_0 + vlc_tick_from_ms(50);
        assert!(timer.poll(t_late));
        assert_eq!(timer.command().runs, 2);
        assert_eq!(timer.next_deadline(), VLC_TICK_0 + vlc_tick_from_ms(60));

        OsTimer::stop(&mut timer);
        assert!(!timer.is_active());
        assert_eq!(timer.next_deadline(), VLC_TICK_INVALID);
    }

    #[test]
    fn queue_dispatch_purge_and_validation() {
        let hwnd = Hwnd::new(0xCC);
        let mut timer_a = Win32Timer::with_timer_id(10, CountingCmd::default(), hwnd, 101).unwrap();
        let mut timer_b = Win32Timer::with_timer_id(10, CountingCmd::default(), hwnd, 202).unwrap();
        let mut queue = WmTimerQueue::new();

        assert!(timer_a.start_checked(VLC_TICK_0, 10, false).is_ok());
        assert!(timer_b.start_checked(VLC_TICK_0, 10, false).is_ok());

        assert!(timer_a.poll_into_queue(VLC_TICK_0 + vlc_tick_from_ms(10), &mut queue));
        assert!(timer_b.poll_into_queue(VLC_TICK_0 + vlc_tick_from_ms(10), &mut queue));
        assert!(timer_a.poll_into_queue(VLC_TICK_0 + vlc_tick_from_ms(20), &mut queue));
        assert_eq!(queue.len(), 3);

        // Destructor purge removes only timer_a's pending WM_TIMER messages.
        let purged = timer_a.destroy_in_queue(&mut queue);
        assert_eq!(purged, 2);
        assert!(!timer_a.is_active());
        assert_eq!(queue.len(), 1);

        // Dispatching delivers the remaining message to timer_b.
        assert_eq!(timer_b.dispatch_from_queue(&mut queue), 1);
        assert_eq!(timer_b.command().runs, 1);
        assert!(queue.is_empty());

        // Validation guards.
        assert!(matches!(
            Win32Timer::with_timer_id(1, CountingCmd::default(), hwnd, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            timer_b.set_clock(VLC_TICK_INVALID),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            timer_b.start_checked(VLC_TICK_0, -1, false),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
