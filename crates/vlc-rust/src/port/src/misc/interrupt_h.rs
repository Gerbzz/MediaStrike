//! Pure-Rust port of `videolan/vlc` `src/misc/interrupt.h`.
//!
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! Ported to safe pure Rust under the terms of the GNU Lesser General Public
//! License as published by the Free Software Foundation; either version 2.1
//! of the License, or (at your option) any later version.
//!
//! Declares the internal VLC interruption context (`struct vlc_interrupt`)
//! and its initialization/deinitialization routines (`vlc_interrupt_init`,
//! `vlc_interrupt_deinit`).

use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Upstream header guard constant (`LIBVLC_INPUT_SIGNAL_H`).
pub const LIBVLC_INPUT_SIGNAL_H: i32 = 1;

/// Safe Rust equivalent of `void (*callback)(void *)` + `void *data`.
///
/// Any opaque state (`void *data`) is captured safely inside the closure.
pub type VlcInterruptCallback = Box<dyn FnMut() + Send + 'static>;

/// Mutex-protected state inside [`vlc_interrupt`].
#[derive(Default)]
pub struct VlcInterruptState {
    pub interrupted: bool,
    pub callback: Option<VlcInterruptCallback>,
}

/// Internal VLC interruption context (`struct vlc_interrupt`).
///
/// Coordinates asynchronous cancellation/wakeup between a target waiting thread
/// and signaling threads without raw pointers or unsafe code.
pub struct vlc_interrupt {
    pub lock: Mutex<VlcInterruptState>,
    pub killed: AtomicBool,
}

/// Idiomatic PascalCase alias for [`vlc_interrupt`].
pub type VlcInterrupt = vlc_interrupt;

impl Default for vlc_interrupt {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for vlc_interrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ds = f.debug_struct("vlc_interrupt");
        ds.field("killed", &self.killed.load(Ordering::Relaxed));
        match self.lock.try_lock() {
            Ok(state) => ds
                .field("interrupted", &state.interrupted)
                .field("has_callback", &state.callback.is_some()),
            Err(_) => ds.field("lock", &"<locked>"),
        };
        ds.finish()
    }
}

impl vlc_interrupt {
    /// Creates a newly initialized interruption context.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(VlcInterruptState {
                interrupted: false,
                callback: None,
            }),
            killed: AtomicBool::new(false),
        }
    }

    /// Initializes (or resets) an interruption context in place (`vlc_interrupt_init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Deinitializes an interruption context (`vlc_interrupt_deinit`).
    ///
    /// Upstream asserts that no wakeup callback remains registered.
    pub fn deinit(&mut self) -> VlcResult<()> {
        let state = self
            .lock
            .get_mut()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        if state.callback.is_some() {
            return Err(VlcError::Generic(
                "cannot deinit interrupt context while callback is registered".into(),
            ));
        }
        state.interrupted = false;
        self.killed.store(false, Ordering::Release);
        Ok(())
    }

    /// Returns whether this context has been permanently killed (`atomic_load(&ctx->killed)`).
    pub fn is_killed(&self) -> bool {
        self.killed.load(Ordering::Acquire)
    }

    /// Updates the atomic `killed` flag.
    pub fn set_killed(&self, killed: bool) {
        self.killed.store(killed, Ordering::Release);
    }

    /// Returns whether a pending interruption is currently latched.
    pub fn is_interrupted(&self) -> VlcResult<bool> {
        let state = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        Ok(state.interrupted)
    }

    /// Returns whether a wakeup callback is currently registered.
    pub fn has_callback(&self) -> VlcResult<bool> {
        let state = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        Ok(state.callback.is_some())
    }

    /// Raises an interruption on this context, invoking any registered callback under the lock.
    pub fn raise(&self) -> VlcResult<()> {
        let mut state = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        state.interrupted = true;
        if let Some(cb) = state.callback.as_mut() {
            cb();
        }
        Ok(())
    }

    /// Marks the context as killed and raises an interruption.
    pub fn kill(&self) -> VlcResult<()> {
        self.killed.store(true, Ordering::Release);
        self.raise()
    }

    /// Registers a wakeup callback before entering an interruptible wait.
    ///
    /// If an interruption was already latched, the callback is invoked immediately
    /// while holding the context lock.
    pub fn prepare<F>(&self, cb: F) -> VlcResult<()>
    where
        F: FnMut() + Send + 'static,
    {
        let mut state = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        if state.callback.is_some() {
            return Err(VlcError::Generic(
                "interrupt callback already registered".into(),
            ));
        }
        let interrupted = state.interrupted;
        let registered = state.callback.insert(Box::new(cb));
        if interrupted {
            registered();
        }
        Ok(())
    }

    /// Unregisters the wakeup callback after an interruptible wait and clears the latched flag.
    ///
    /// Returns `Ok(true)` if an interruption had occurred (`EINTR`), or `Ok(false)` otherwise.
    pub fn finish(&self) -> VlcResult<bool> {
        let mut state = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("interrupt mutex poisoned".into()))?;
        state.callback = None;
        let was_interrupted = state.interrupted;
        state.interrupted = false;
        Ok(was_interrupted)
    }
}

/// Initializes an interruption context (`vlc_interrupt_init`).
pub fn vlc_interrupt_init(ctx: &mut vlc_interrupt) {
    ctx.init();
}

/// Deinitializes an interruption context (`vlc_interrupt_deinit`).
///
/// Fails if a callback is still registered on `ctx`.
pub fn vlc_interrupt_deinit(ctx: &mut vlc_interrupt) -> VlcResult<()> {
    ctx.deinit()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn init_and_deinit_defaults() {
        assert_eq!(LIBVLC_INPUT_SIGNAL_H, 1);

        let mut ctx = vlc_interrupt::new();
        vlc_interrupt_init(&mut ctx);

        assert!(!ctx.is_killed());
        assert_eq!(ctx.is_interrupted().unwrap(), false);
        assert_eq!(ctx.has_callback().unwrap(), false);
        assert!(vlc_interrupt_deinit(&mut ctx).is_ok());
    }

    #[test]
    fn deinit_rejects_active_callback() {
        let mut ctx = VlcInterrupt::new();
        ctx.prepare(|| {}).unwrap();
        assert!(ctx.has_callback().unwrap());
        assert!(vlc_interrupt_deinit(&mut ctx).is_err());

        assert_eq!(ctx.finish().unwrap(), false);
        assert!(vlc_interrupt_deinit(&mut ctx).is_ok());
    }

    #[test]
    fn prepare_raise_finish_lifecycle() {
        let ctx = VlcInterrupt::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_cb = Arc::clone(&hits);

        ctx.prepare(move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();

        assert_eq!(hits.load(Ordering::SeqCst), 0);
        ctx.raise().unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(ctx.is_interrupted().unwrap(), true);

        // First finish consumes the latched interruption; second returns false.
        assert_eq!(ctx.finish().unwrap(), true);
        assert_eq!(ctx.is_interrupted().unwrap(), false);
        assert_eq!(ctx.has_callback().unwrap(), false);
        assert_eq!(ctx.finish().unwrap(), false);
    }

    #[test]
    fn prepare_after_raise_fires_immediately_and_kill_sets_flag() {
        let mut ctx = VlcInterrupt::new();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits_cb = Arc::clone(&hits);

        ctx.raise().unwrap();
        ctx.prepare(move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert_eq!(ctx.finish().unwrap(), true);

        let kill_hits = Arc::new(AtomicUsize::new(0));
        let kill_hits_cb = Arc::clone(&kill_hits);
        ctx.prepare(move || {
            kill_hits_cb.fetch_add(1, Ordering::SeqCst);
        })
        .unwrap();
        ctx.kill().unwrap();
        assert!(ctx.is_killed());
        assert_eq!(kill_hits.load(Ordering::SeqCst), 1);
        assert_eq!(ctx.finish().unwrap(), true);

        vlc_interrupt_init(&mut ctx);
        assert!(!ctx.is_killed());
        assert_eq!(ctx.is_interrupted().unwrap(), false);
    }
}
