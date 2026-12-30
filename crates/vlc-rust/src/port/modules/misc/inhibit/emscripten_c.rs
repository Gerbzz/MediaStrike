//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/emscripten.c`.
//!
//! Web browser power-management / screen-saver inhibition via the Screen Wake
//! Lock API (`navigator.wakeLock`), modeled cleanly over a safe pure-Rust
//! [`WakeLockBackend`] abstraction without `unsafe` or FFI.
//!
//! Upstream provenance:
//! - Source: `modules/misc/inhibit/emscripten.c`
//! - Copyright (c) 2025-2026 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// No inhibition (`VLC_INHIBIT_NONE` from `vlc_inhibit.h`).
pub const VLC_INHIBIT_NONE: u32 = 0;
/// Processor is in use — do not suspend (`VLC_INHIBIT_SUSPEND`).
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// Display is in use — do not blank/lock (`VLC_INHIBIT_DISPLAY`).
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// Audio inhibition flags (`VLC_INHIBIT_AUDIO`).
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// Video inhibition flags (`VLC_INHIBIT_VIDEO`).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Upstream VLC module shortname (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Emscripten screensaver";
/// Upstream VLC module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Web browser screen saver inhibition";
/// Upstream VLC module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "inhibit";
/// Upstream VLC module capability score (`set_capability(..., 10)`).
pub const MODULE_SCORE: i32 = 10;
/// Upstream VLC module subcategory (`SUBCAT_ADVANCED_MISC`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_ADVANCED_MISC";

/// Static module descriptor mirroring the upstream `vlc_module_begin()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EmscriptenModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Module descriptor instance for `emscripten.c`.
pub const MODULE_DESCRIPTOR: EmscriptenModuleDescriptor = EmscriptenModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: MODULE_SUBCATEGORY,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Private inhibitor state (`struct vlc_inhibit_sys`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInhibitSys {
    /// Slot index into `Module.wakeLocks`.
    pub id: u32,
}

/// Action decided by `Inhibit()` for a given `flags` bitmask.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WakeLockAction {
    /// `flags == VLC_INHIBIT_AUDIO`: returns immediately without touching wake locks.
    NoOp,
    /// `flags == VLC_INHIBIT_VIDEO`: requests a `"screen"` wake lock at `index`.
    RequestScreen { index: u32 },
    /// Any other flags value (e.g. `VLC_INHIBIT_NONE`): releases the wake lock at `index`.
    Release { index: u32 },
}

/// Classifies an `Inhibit(ih, flags)` call identically to upstream `emscripten.c`.
#[inline]
pub const fn classify_inhibit_action(id: u32, flags: u32) -> WakeLockAction {
    if flags == VLC_INHIBIT_AUDIO {
        return WakeLockAction::NoOp;
    }

    let inhibit = flags == VLC_INHIBIT_VIDEO;
    if inhibit {
        WakeLockAction::RequestScreen { index: id }
    } else {
        WakeLockAction::Release { index: id }
    }
}

/// Abstraction over the Emscripten `Module.wakeLocks` and `navigator.wakeLock` host.
pub trait WakeLockBackend {
    /// Allocates a new wake-lock slot in `Module.wakeLocks` (initialized to `undefined`)
    /// and returns its slot index (`Open`).
    fn alloc_slot(&mut self) -> VlcResult<u32>;

    /// Requests `navigator.wakeLock.request("screen")` for `index`.
    fn request_screen(&mut self, index: u32);

    /// Releases the lock at `Module.wakeLocks.at(index)` if present, or logs an error.
    fn release(&mut self, index: u32);
}

impl<T: WakeLockBackend> WakeLockBackend for Arc<Mutex<T>> {
    fn alloc_slot(&mut self) -> VlcResult<u32> {
        let mut guard = self
            .lock()
            .map_err(|_| VlcError::Generic("wake lock registry mutex poisoned".to_owned()))?;
        guard.alloc_slot()
    }

    fn request_screen(&mut self, index: u32) {
        if let Ok(mut guard) = self.lock() {
            guard.request_screen(index);
        }
    }

    fn release(&mut self, index: u32) {
        if let Ok(mut guard) = self.lock() {
            guard.release(index);
        }
    }
}

/// Sentinel representing an active browser `"screen"` wake lock (`WakeLockSentinel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ScreenWakeLock {
    pub slot_index: u32,
}

/// Pure-Rust in-memory simulation of Emscripten's `Module.wakeLocks` array and
/// `navigator.wakeLock` behavior.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InMemoryWakeLockRegistry {
    slots: Vec<Option<ScreenWakeLock>>,
    available: bool,
    unavailable_reason: String,
    errors: Vec<String>,
}

impl Default for InMemoryWakeLockRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryWakeLockRegistry {
    /// Creates an empty `Module.wakeLocks` registry with WakeLock enabled.
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            available: true,
            unavailable_reason: "NotAllowedError: WakeLock disabled".to_owned(),
            errors: Vec::new(),
        }
    }

    /// Configures whether `navigator.wakeLock.request("screen")` succeeds or rejects.
    pub fn set_available(&mut self, available: bool, reason: impl Into<String>) {
        self.available = available;
        self.unavailable_reason = reason.into();
    }

    /// Returns the number of allocated slots in `Module.wakeLocks`.
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Returns `true` if slot `index` currently holds an active screen wake lock.
    pub fn is_locked(&self, index: u32) -> bool {
        self.slots
            .get(index as usize)
            .and_then(|entry| *entry)
            .is_some()
    }

    /// Returns all logged `console.error` diagnostics in order.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}

impl WakeLockBackend for InMemoryWakeLockRegistry {
    fn alloc_slot(&mut self) -> VlcResult<u32> {
        let id = u32::try_from(self.slots.len()).map_err(|_| VlcError::NoMem)?;
        self.slots.push(None);
        Ok(id)
    }

    fn request_screen(&mut self, index: u32) {
        let idx = index as usize;
        if idx >= self.slots.len() {
            self.errors.push(format!("WakeLock {index} invalid"));
            return;
        }

        if self.available {
            self.slots[idx] = Some(ScreenWakeLock { slot_index: index });
        } else {
            self.errors
                .push(format!("WakeLocks are unavailable: {}", self.unavailable_reason));
            self.slots[idx] = None;
        }
    }

    fn release(&mut self, index: u32) {
        let idx = index as usize;
        match self.slots.get_mut(idx) {
            Some(slot @ Some(_)) => {
                *slot = None;
            }
            _ => {
                self.errors.push(format!("WakeLock {index} invalid"));
            }
        }
    }
}

/// Active Emscripten screen-saver inhibitor instance (`vlc_inhibit_t`).
#[derive(Debug)]
pub struct EmscriptenInhibit<B: WakeLockBackend = InMemoryWakeLockRegistry> {
    sys: VlcInhibitSys,
    backend: B,
}

impl EmscriptenInhibit<InMemoryWakeLockRegistry> {
    /// Opens an inhibitor instance backed by a fresh [`InMemoryWakeLockRegistry`].
    pub fn open_in_memory() -> VlcResult<Self> {
        Self::open(InMemoryWakeLockRegistry::new())
    }
}

impl<B: WakeLockBackend> EmscriptenInhibit<B> {
    /// Mirrors `Open(vlc_object_t *obj)`: allocates `VlcInhibitSys` and registers a slot.
    pub fn open(mut backend: B) -> VlcResult<Self> {
        let id = backend.alloc_slot()?;
        Ok(Self {
            sys: VlcInhibitSys { id },
            backend,
        })
    }

    /// Mirrors `Inhibit(vlc_inhibit_t *ih, unsigned flags)`.
    pub fn inhibit(&mut self, flags: u32) {
        match classify_inhibit_action(self.sys.id, flags) {
            WakeLockAction::NoOp => {}
            WakeLockAction::RequestScreen { index } => self.backend.request_screen(index),
            WakeLockAction::Release { index } => self.backend.release(index),
        }
    }

    /// Returns the `vlc_inhibit_sys` slot descriptor.
    pub fn sys(&self) -> VlcInhibitSys {
        self.sys
    }

    /// Borrows the underlying [`WakeLockBackend`].
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Mutably borrows the underlying [`WakeLockBackend`].
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Mirrors `Close(vlc_object_t *obj)`: frees `sys` and returns the backend.
    pub fn close(self) -> B {
        self.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_metadata_and_flag_constants_match_upstream() {
        assert_eq!(VLC_INHIBIT_NONE, 0);
        assert_eq!(VLC_INHIBIT_SUSPEND, 0x1);
        assert_eq!(VLC_INHIBIT_DISPLAY, 0x2);
        assert_eq!(VLC_INHIBIT_AUDIO, 0x1);
        assert_eq!(VLC_INHIBIT_VIDEO, 0x3);

        assert_eq!(MODULE_DESCRIPTOR.shortname, "Emscripten screensaver");
        assert_eq!(
            MODULE_DESCRIPTOR.description,
            "Web browser screen saver inhibition"
        );
        assert_eq!(MODULE_DESCRIPTOR.capability, "inhibit");
        assert_eq!(MODULE_DESCRIPTOR.score, 10);
        assert_eq!(MODULE_DESCRIPTOR.subcategory, "SUBCAT_ADVANCED_MISC");
    }

    #[test]
    fn audio_flag_is_noop_and_video_acquires_then_none_releases() {
        let mut ih = EmscriptenInhibit::open_in_memory().expect("open should succeed");
        let id = ih.sys().id;
        assert_eq!(id, 0);
        assert!(!ih.backend().is_locked(id));

        // VLC_INHIBIT_AUDIO returns early without acquiring or releasing.
        ih.inhibit(VLC_INHIBIT_AUDIO);
        assert!(!ih.backend().is_locked(id));
        assert!(ih.backend().errors().is_empty());

        // VLC_INHIBIT_VIDEO acquires the screen wake lock.
        ih.inhibit(VLC_INHIBIT_VIDEO);
        assert!(ih.backend().is_locked(id));

        // VLC_INHIBIT_AUDIO while locked also returns early without releasing.
        ih.inhibit(VLC_INHIBIT_AUDIO);
        assert!(ih.backend().is_locked(id));

        // VLC_INHIBIT_NONE releases the wake lock.
        ih.inhibit(VLC_INHIBIT_NONE);
        assert!(!ih.backend().is_locked(id));
        assert!(ih.backend().errors().is_empty());
    }

    #[test]
    fn releasing_when_unlocked_logs_invalid_and_unavailable_clears_slot() {
        let mut ih = EmscriptenInhibit::open_in_memory().expect("open should succeed");
        let id = ih.sys().id;

        // Releasing before any lock is held logs "WakeLock <id> invalid".
        ih.inhibit(VLC_INHIBIT_NONE);
        assert_eq!(ih.backend().errors(), &["WakeLock 0 invalid".to_owned()]);

        // Simulate navigator.wakeLock.request("screen") rejecting.
        ih.backend_mut()
            .set_available(false, "permission denied");
        ih.inhibit(VLC_INHIBIT_VIDEO);
        assert!(!ih.backend().is_locked(id));
        assert_eq!(
            ih.backend().errors(),
            &[
                "WakeLock 0 invalid".to_owned(),
                "WakeLocks are unavailable: permission denied".to_owned(),
            ]
        );
    }

    #[test]
    fn multiple_instances_share_registry_with_sequential_ids() {
        let shared = Arc::new(Mutex::new(InMemoryWakeLockRegistry::new()));
        let mut first = EmscriptenInhibit::open(Arc::clone(&shared)).expect("open first");
        let mut second = EmscriptenInhibit::open(Arc::clone(&shared)).expect("open second");

        assert_eq!(first.sys().id, 0);
        assert_eq!(second.sys().id, 1);

        first.inhibit(VLC_INHIBIT_VIDEO);
        second.inhibit(VLC_INHIBIT_VIDEO);
        {
            let guard = shared.lock().unwrap();
            assert_eq!(guard.slot_count(), 2);
            assert!(guard.is_locked(0));
            assert!(guard.is_locked(1));
        }

        // Closing frees p_sys without disturbing other slots.
        drop(first.close());
        second.inhibit(VLC_INHIBIT_NONE);
        {
            let guard = shared.lock().unwrap();
            assert!(guard.is_locked(0));
            assert!(!guard.is_locked(1));
        }
    }
}
