//! Pure-Rust port of `videolan/vlc` `src/misc/exit.c`: LibVLC termination event.
//!
//! Upstream source: `src/misc/exit.c`
//! Copyright (C) 2009-2010 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Boxed thread-safe termination callback replacing C's `(void (*handler)(void *), void *opaque)`.
pub type ExitHandler = Box<dyn FnMut() + Send + 'static>;

/// LibVLC exit event state (`vlc_exit_t` from `src/libvlc.h`).
pub struct VlcExit {
    lock: Mutex<Option<ExitHandler>>,
}

/// C-style type alias for `VlcExit`.
pub type vlc_exit_t = VlcExit;

impl Default for VlcExit {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcExit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcExit")
            .field("has_handler", &self.has_handler())
            .finish()
    }
}

impl VlcExit {
    /// Creates an initialized `VlcExit` with no registered exit handler.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(None),
        }
    }

    /// Returns `true` if an exit handler is currently registered.
    pub fn has_handler(&self) -> bool {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        guard.is_some()
    }

    /// Replaces the current exit handler (`None` clears the handler).
    pub fn set_handler(&self, handler: Option<ExitHandler>) {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = handler;
    }

    /// Registers a typed `(handler, opaque)` callback pair matching C's `void (*)(void *)`.
    pub fn set_handler_with_opaque<T: Send + 'static>(
        &self,
        handler: fn(&mut T),
        mut opaque: T,
    ) {
        self.set_handler(Some(Box::new(move || handler(&mut opaque))));
    }

    /// Invokes the registered exit handler under the lock, if present.
    ///
    /// Returns `true` if a handler was registered and called, or `false` otherwise.
    pub fn trigger(&self) -> bool {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(handler) = guard.as_mut() {
            handler();
            true
        } else {
            false
        }
    }
}

/// Private LibVLC instance state (`libvlc_priv_t` exit subset from `src/libvlc.h`).
#[derive(Debug, Default)]
pub struct LibVlcPriv {
    pub exit: VlcExit,
}

/// C-style type alias for `LibVlcPriv`.
pub type libvlc_priv_t = LibVlcPriv;

/// Self-contained LibVLC instance representation (`libvlc_int_t`).
#[derive(Debug, Default)]
pub struct LibVlcInt {
    priv_data: LibVlcPriv,
    debug_messages: Mutex<Vec<String>>,
}

/// C-style type alias for `LibVlcInt`.
pub type libvlc_int_t = LibVlcInt;

impl LibVlcInt {
    /// Creates a new `LibVlcInt` instance with an initialized `VlcExit`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a debug message (mirroring `msg_Dbg(p_libvlc, ...)`).
    pub fn msg_dbg(&self, msg: impl Into<String>) {
        let mut log = self
            .debug_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        log.push(msg.into());
    }

    /// Returns a snapshot of recorded debug messages.
    pub fn debug_messages(&self) -> Vec<String> {
        let log = self
            .debug_messages
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        log.clone()
    }

    /// Returns a reference to the instance's `VlcExit` handler state.
    pub fn exit(&self) -> &VlcExit {
        &self.priv_data.exit
    }
}

/// Returns a reference to the private LibVLC data (`libvlc_priv` in `src/libvlc.h`).
pub fn libvlc_priv(libvlc: &LibVlcInt) -> &LibVlcPriv {
    &libvlc.priv_data
}

/// Returns a mutable reference to the private LibVLC data (`libvlc_priv` in `src/libvlc.h`).
pub fn libvlc_priv_mut(libvlc: &mut LibVlcInt) -> &mut LibVlcPriv {
    &mut libvlc.priv_data
}

/// Initializes a `vlc_exit_t` struct (`vlc_ExitInit` in `src/misc/exit.c`).
pub fn vlc_ExitInit(exit: &mut VlcExit) {
    *exit = VlcExit::new();
}

/// Registers a callback for the LibVLC exit event (`libvlc_SetExitHandler` in `src/misc/exit.c`).
///
/// Passing `None` clears any previously registered callback (equivalent to `handler = NULL`).
pub fn libvlc_SetExitHandler(p_libvlc: &LibVlcInt, handler: Option<ExitHandler>) {
    let exit = &libvlc_priv(p_libvlc).exit;
    exit.set_handler(handler);
}

/// Registers a C-style `(handler, opaque)` callback for the LibVLC exit event.
pub fn libvlc_SetExitHandlerWithOpaque<T: Send + 'static>(
    p_libvlc: &LibVlcInt,
    handler: fn(&mut T),
    opaque: T,
) {
    let exit = &libvlc_priv(p_libvlc).exit;
    exit.set_handler_with_opaque(handler, opaque);
}

/// Posts an exit signal to the LibVLC instance (`libvlc_Quit` in `src/misc/exit.c`).
///
/// This function should only be called on behalf of the user.
pub fn libvlc_Quit(p_libvlc: &LibVlcInt) {
    let exit = &libvlc_priv(p_libvlc).exit;

    p_libvlc.msg_dbg("exiting");
    if !exit.trigger() {
        p_libvlc.msg_dbg("no exit handler");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[test]
    fn exit_init_resets_handler() {
        let mut exit = VlcExit::new();
        assert!(!exit.has_handler());

        exit.set_handler(Some(Box::new(|| {})));
        assert!(exit.has_handler());

        vlc_ExitInit(&mut exit);
        assert!(!exit.has_handler());
        assert!(!exit.trigger());
    }

    #[test]
    fn quit_without_handler_logs_missing_handler() {
        let libvlc = LibVlcInt::new();
        libvlc_Quit(&libvlc);

        assert_eq!(
            libvlc.debug_messages(),
            vec!["exiting".to_string(), "no exit handler".to_string()]
        );
    }

    #[test]
    fn set_exit_handler_and_quit_invokes_and_clears() {
        let libvlc = LibVlcInt::new();
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_clone = Arc::clone(&calls);

        libvlc_SetExitHandler(
            &libvlc,
            Some(Box::new(move || {
                calls_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );

        libvlc_Quit(&libvlc);
        libvlc_Quit(&libvlc);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            libvlc.debug_messages(),
            vec!["exiting".to_string(), "exiting".to_string()]
        );

        libvlc_SetExitHandler(&libvlc, None);
        libvlc_Quit(&libvlc);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            libvlc.debug_messages(),
            vec![
                "exiting".to_string(),
                "exiting".to_string(),
                "exiting".to_string(),
                "no exit handler".to_string(),
            ]
        );
    }

    #[test]
    fn set_exit_handler_with_opaque_mutates_state() {
        struct OpaqueState {
            flag: Arc<AtomicBool>,
            ticks: usize,
        }

        fn on_exit(state: &mut OpaqueState) {
            state.ticks += 1;
            state.flag.store(true, Ordering::SeqCst);
        }

        let flag = Arc::new(AtomicBool::new(false));
        let libvlc = LibVlcInt::new();
        libvlc_SetExitHandlerWithOpaque(
            &libvlc,
            on_exit,
            OpaqueState {
                flag: Arc::clone(&flag),
                ticks: 0,
            },
        );

        libvlc_Quit(&libvlc);
        assert!(flag.load(Ordering::SeqCst));
        assert!(libvlc.exit().has_handler());
    }
}
