//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/os_loop.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/os_loop.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)

use crate::prelude::*;

/// Safe, pure-Rust handle identifying a VLC interface thread (`intf_thread_t *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct IntfThreadHandle(pub u64);

impl IntfThreadHandle {
    /// Sentinel representing a null/unassigned interface thread pointer.
    pub const INVALID: Self = Self(0);

    /// Creates a new handle from a non-zero interface identifier.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns `true` if this handle refers to a valid interface thread.
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Base interface for skins2 objects bound to a VLC interface thread.
///
/// Mirrors `SkinObject` from `skin_common.hpp` as inherited by `OSLoop`.
pub trait SkinObject {
    /// Returns the associated interface thread handle (`SkinObject::getIntf()`).
    fn get_intf(&self) -> IntfThreadHandle;
}

/// Execution lifecycle state of an OS event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OsLoopState {
    /// Event loop has been constructed but has not started yet.
    #[default]
    Idle,
    /// Event loop is actively processing events.
    Running,
    /// Exit has been requested via [`OsLoop::exit`].
    ExitRequested,
    /// Event loop has terminated and returned from [`OsLoop::run`].
    Exited,
}

/// Shared base state mirroring the protected `OSLoop(intf_thread_t *pIntf)`
/// constructor (`SkinObject(pIntf)`) and deterministic loop lifecycle tracking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsLoopBase {
    intf: IntfThreadHandle,
    state: OsLoopState,
}

impl OsLoopBase {
    /// Constructs the base state bound to `intf`, matching
    /// `OSLoop(intf_thread_t *pIntf) : SkinObject(pIntf)`.
    pub const fn new(intf: IntfThreadHandle) -> Self {
        Self {
            intf,
            state: OsLoopState::Idle,
        }
    }

    /// Returns the bound interface thread handle (`getIntf()`).
    pub const fn get_intf(&self) -> IntfThreadHandle {
        self.intf
    }

    /// Returns the current lifecycle state of the event loop.
    pub const fn state(&self) -> OsLoopState {
        self.state
    }

    /// Transitions the loop into [`OsLoopState::Running`].
    ///
    /// Returns an error if the loop is already running or awaiting exit.
    pub fn enter(&mut self) -> VlcResult<()> {
        match self.state {
            OsLoopState::Idle | OsLoopState::Exited => {
                self.state = OsLoopState::Running;
                Ok(())
            }
            OsLoopState::Running | OsLoopState::ExitRequested => Err(VlcError::Generic(
                "OSLoop is already active".to_string(),
            )),
        }
    }

    /// Records an exit request (`OSLoop::exit()`).
    pub fn request_exit(&mut self) {
        if self.state == OsLoopState::Running {
            self.state = OsLoopState::ExitRequested;
        }
    }

    /// Marks the loop as having exited after leaving `run()`.
    pub fn finish(&mut self) {
        self.state = OsLoopState::Exited;
    }

    /// Returns `true` while the loop is running and exit has not been requested.
    pub const fn is_running(&self) -> bool {
        matches!(self.state, OsLoopState::Running)
    }

    /// Returns `true` if exit has been requested or the loop has already exited.
    pub const fn should_exit(&self) -> bool {
        matches!(
            self.state,
            OsLoopState::ExitRequested | OsLoopState::Exited
        )
    }
}

impl SkinObject for OsLoopBase {
    fn get_intf(&self) -> IntfThreadHandle {
        self.intf
    }
}

/// Abstract trait for the OS-specific skins2 main event loop.
///
/// Mirrors `class OSLoop : public SkinObject` in
/// `modules/gui/skins2/src/os_loop.hpp`.
pub trait OsLoop: SkinObject {
    /// Enter the main event loop (`virtual void run() = 0`).
    fn run(&mut self);

    /// Exit the main event loop (`virtual void exit() = 0`).
    fn exit(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestOsLoop {
        base: OsLoopBase,
        ticks_processed: usize,
        max_ticks: usize,
    }

    impl TestOsLoop {
        fn new(intf: IntfThreadHandle, max_ticks: usize) -> Self {
            Self {
                base: OsLoopBase::new(intf),
                ticks_processed: 0,
                max_ticks,
            }
        }
    }

    impl SkinObject for TestOsLoop {
        fn get_intf(&self) -> IntfThreadHandle {
            self.base.get_intf()
        }
    }

    impl OsLoop for TestOsLoop {
        fn run(&mut self) {
            if self.base.enter().is_err() {
                return;
            }
            while self.base.is_running() {
                self.ticks_processed += 1;
                if self.ticks_processed >= self.max_ticks {
                    self.exit();
                }
            }
            self.base.finish();
        }

        fn exit(&mut self) {
            self.base.request_exit();
        }
    }

    #[test]
    fn intf_handle_validity_and_base_binding() {
        assert!(!IntfThreadHandle::INVALID.is_valid());
        let handle = IntfThreadHandle::new(42);
        assert!(handle.is_valid());

        let base = OsLoopBase::new(handle);
        assert_eq!(base.get_intf(), handle);
        assert_eq!(base.state(), OsLoopState::Idle);
        assert!(!base.is_running());
        assert!(!base.should_exit());
    }

    #[test]
    fn os_loop_trait_dispatch_runs_and_exits_cleanly() {
        let handle = IntfThreadHandle::new(7);
        let mut loop_impl = TestOsLoop::new(handle, 4);
        let dyn_loop: &mut dyn OsLoop = &mut loop_impl;

        assert_eq!(dyn_loop.get_intf(), handle);
        dyn_loop.run();

        assert_eq!(loop_impl.ticks_processed, 4);
        assert_eq!(loop_impl.base.state(), OsLoopState::Exited);
        assert!(loop_impl.base.should_exit());
    }

    #[test]
    fn base_rejects_reentrant_enter_and_allows_restart_after_exit() {
        let mut base = OsLoopBase::new(IntfThreadHandle::new(1));
        assert!(base.enter().is_ok());
        assert!(base.is_running());
        assert!(base.enter().is_err());

        base.request_exit();
        assert_eq!(base.state(), OsLoopState::ExitRequested);
        assert!(base.should_exit());
        assert!(base.enter().is_err());

        base.finish();
        assert_eq!(base.state(), OsLoopState::Exited);
        assert!(base.enter().is_ok());
        assert_eq!(base.state(), OsLoopState::Running);
    }
}
