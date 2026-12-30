//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_timer.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/os2/os2_timer.hpp` (and companion
//!   `os2_timer.cpp` / `src/os_timer.hpp` interface contracts)
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - License: GPL-2.0-or-later (compatible with MediaStrike's VLC
//!   LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Null OS/2 Presentation Manager window handle (`NULLHANDLE`).
pub const NULLHANDLE: Hwnd = 0;

/// OS/2 timer identifier (`ID_TIMER`) passed to `WinStartTimer` / `WinStopTimer`.
pub const ID_TIMER: u32 = 0x100;

/// Registered OS/2 Presentation Manager window class name (`OS2_TIMER_CLASS`).
pub const OS2_TIMER_CLASS: &str = "OS2Timer Window Class";

/// Opaque OS/2 Presentation Manager window handle (`HWND`).
pub type Hwnd = usize;

/// Opaque reference to a VLC interface thread (`intf_thread_t *`).
pub type IntfThreadRef = usize;

/// Monotonic allocator for virtual OS/2 timer window handles.
static NEXT_TIMER_HWND: AtomicUsize = AtomicUsize::new(1);

fn alloc_timer_hwnd() -> Hwnd {
    loop {
        let id = NEXT_TIMER_HWND.fetch_add(1, Ordering::Relaxed);
        if id != NULLHANDLE {
            return id;
        }
    }
}

/// Base command interface corresponding to `CmdGeneric` in `skins2/commands/cmd_generic.hpp`.
pub trait CmdGeneric {
    /// Execute the command action.
    fn execute(&mut self);

    /// Return the symbolic command type name.
    fn get_type(&self) -> &str {
        ""
    }

    /// Check whether this command may be coalesced/removed during queue reduction.
    fn check_remove(&self) -> bool {
        true
    }
}

impl<T: CmdGeneric + ?Sized> CmdGeneric for Box<T> {
    fn execute(&mut self) {
        (**self).execute();
    }

    fn get_type(&self) -> &str {
        (**self).get_type()
    }

    fn check_remove(&self) -> bool {
        (**self).check_remove()
    }
}

/// Closure-backed adapter implementing [`CmdGeneric`].
#[derive(Debug)]
pub struct FnCommand<F> {
    name: &'static str,
    func: F,
}

impl<F: FnMut()> FnCommand<F> {
    /// Wrap a closure as a [`CmdGeneric`] callback.
    pub const fn new(name: &'static str, func: F) -> Self {
        Self { name, func }
    }
}

impl<F: FnMut()> CmdGeneric for FnCommand<F> {
    fn execute(&mut self) {
        (self.func)();
    }

    fn get_type(&self) -> &str {
        self.name
    }
}

/// Abstract OS-specific timer contract corresponding to `OSTimer` in `skins2/src/os_timer.hpp`.
pub trait OsTimer {
    /// (Re)start the timer with the given delay in milliseconds.
    ///
    /// If `one_shot` is `true`, stop the timer after the first callback execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer if it is currently active.
    fn stop(&mut self);
}

/// OS/2 specific timer corresponding to `OS2Timer` in `modules/gui/skins2/os2/os2_timer.hpp`.
#[derive(Debug)]
pub struct Os2Timer<C: CmdGeneric> {
    /// Parent interface thread handle (`pIntf` in `SkinObject`).
    intf: IntfThreadRef,
    /// Command to execute (`m_rCommand`).
    command: C,
    /// Delay between two executions (`m_interval`).
    interval: VlcTick,
    /// Flag indicating whether the timer stops after the first execution (`m_oneShot`).
    one_shot: bool,
    /// Handle of the window to which the timer is attached (`m_hWnd`).
    hwnd: Hwnd,
    /// Handle of the timer window (`m_hwndTimer`).
    hwnd_timer: Hwnd,
}

impl<C: CmdGeneric> Os2Timer<C> {
    /// Construct a new [`Os2Timer`] attached to `hwnd` and executing `command`.
    ///
    /// Mirrors `OS2Timer::OS2Timer( intf_thread_t *pIntf, CmdGeneric &rCmd, HWND hWnd )`.
    pub fn new(intf: IntfThreadRef, command: C, hwnd: Hwnd) -> Self {
        Self {
            intf,
            command,
            interval: VLC_TICK_INVALID,
            one_shot: false,
            hwnd,
            hwnd_timer: NULLHANDLE,
        }
    }

    /// Validated variant of [`OsTimer::start`] that rejects negative delays.
    pub fn start_checked(&mut self, delay_ms: i32, one_shot: bool) -> VlcResult<()> {
        if delay_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "OS2Timer delay must be non-negative, got {delay_ms} ms"
            )));
        }
        self.start(delay_ms, one_shot);
        Ok(())
    }

    /// Execute the timer callback and stop automatically if configured as one-shot.
    ///
    /// Mirrors `OS2Timer::execute()`.
    pub fn execute(&mut self) {
        self.command.execute();
        if self.one_shot {
            self.stop();
        }
    }

    /// Return the interface thread reference associated with this timer.
    pub const fn intf(&self) -> IntfThreadRef {
        self.intf
    }

    /// Return the configured interval as a [`VlcTick`] (`m_interval`).
    pub const fn interval(&self) -> VlcTick {
        self.interval
    }

    /// Return the configured interval in milliseconds.
    pub const fn interval_ms(&self) -> i64 {
        ms_from_vlc_tick(self.interval)
    }

    /// Return whether the timer is configured as one-shot (`m_oneShot`).
    pub const fn is_one_shot(&self) -> bool {
        self.one_shot
    }

    /// Return the owning window handle (`m_hWnd`).
    pub const fn hwnd(&self) -> Hwnd {
        self.hwnd
    }

    /// Return the internal timer window handle (`m_hwndTimer`), or [`NULLHANDLE`] when stopped.
    pub const fn hwnd_timer(&self) -> Hwnd {
        self.hwnd_timer
    }

    /// Return `true` when the timer currently has an active timer window handle.
    pub const fn is_running(&self) -> bool {
        self.hwnd_timer != NULLHANDLE
    }

    /// Borrow the underlying command.
    pub const fn command(&self) -> &C {
        &self.command
    }

    /// Mutably borrow the underlying command.
    pub fn command_mut(&mut self) -> &mut C {
        &mut self.command
    }
}

impl<C: CmdGeneric> OsTimer for Os2Timer<C> {
    fn start(&mut self, delay_ms: i32, one_shot: bool) {
        if self.hwnd_timer != NULLHANDLE {
            self.stop();
        }
        let clamped_ms = i64::from(delay_ms.max(0));
        self.interval = vlc_tick_from_ms(clamped_ms);
        self.one_shot = one_shot;
        self.hwnd_timer = alloc_timer_hwnd();
    }

    fn stop(&mut self) {
        if self.hwnd_timer == NULLHANDLE {
            return;
        }
        self.hwnd_timer = NULLHANDLE;
    }
}

impl<C: CmdGeneric> Drop for Os2Timer<C> {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct CounterCmd {
        hits: Rc<Cell<u32>>,
    }

    impl CmdGeneric for CounterCmd {
        fn execute(&mut self) {
            self.hits.set(self.hits.get() + 1);
        }

        fn get_type(&self) -> &str {
            "CounterCmd"
        }
    }

    #[test]
    fn test_initial_state_and_constants() {
        let hits = Rc::new(Cell::new(0));
        let timer = Os2Timer::new(7, CounterCmd { hits }, 0x42);

        assert_eq!(NULLHANDLE, 0);
        assert_eq!(ID_TIMER, 0x100);
        assert_eq!(OS2_TIMER_CLASS, "OS2Timer Window Class");
        assert_eq!(timer.intf(), 7);
        assert_eq!(timer.hwnd(), 0x42);
        assert_eq!(timer.hwnd_timer(), NULLHANDLE);
        assert_eq!(timer.interval(), VLC_TICK_INVALID);
        assert!(!timer.is_running());
        assert!(!timer.is_one_shot());
        assert_eq!(timer.command().get_type(), "CounterCmd");
    }

    #[test]
    fn test_repeating_timer_lifecycle() {
        let hits = Rc::new(Cell::new(0));
        let mut timer = Os2Timer::new(1, CounterCmd { hits: Rc::clone(&hits) }, 100);

        timer.start(25, false);
        assert!(timer.is_running());
        assert_ne!(timer.hwnd_timer(), NULLHANDLE);
        assert_eq!(timer.interval(), vlc_tick_from_ms(25));
        assert_eq!(timer.interval_ms(), 25);
        assert!(!timer.is_one_shot());

        timer.execute();
        timer.execute();
        assert_eq!(hits.get(), 2);
        assert!(timer.is_running());

        timer.stop();
        assert!(!timer.is_running());
        assert_eq!(timer.hwnd_timer(), NULLHANDLE);

        // Stopping an already stopped timer is a safe no-op.
        timer.stop();
        assert!(!timer.is_running());
    }

    #[test]
    fn test_one_shot_stops_after_first_execute() {
        let hits = Rc::new(Cell::new(0));
        let hits_clone = Rc::clone(&hits);
        let cmd = FnCommand::new("one_shot_fn", move || {
            hits_clone.set(hits_clone.get() + 1);
        });
        let mut timer = Os2Timer::new(0, cmd, 55);

        timer.start(10, true);
        assert!(timer.is_running());
        assert!(timer.is_one_shot());

        timer.execute();
        assert_eq!(hits.get(), 1);
        assert!(!timer.is_running());
        assert_eq!(timer.hwnd_timer(), NULLHANDLE);
    }

    #[test]
    fn test_start_checked_and_restart() {
        let hits = Rc::new(Cell::new(0));
        let mut timer = Os2Timer::new(3, CounterCmd { hits }, 9);

        let err = timer.start_checked(-5, false).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(!timer.is_running());

        timer.start_checked(15, false).unwrap();
        let first_handle = timer.hwnd_timer();
        assert_ne!(first_handle, NULLHANDLE);

        timer.start_checked(40, true).unwrap();
        let second_handle = timer.hwnd_timer();
        assert_ne!(second_handle, NULLHANDLE);
        assert_ne!(first_handle, second_handle);
        assert_eq!(timer.interval_ms(), 40);
        assert!(timer.is_one_shot());
    }
}
