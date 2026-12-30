//! Pure-Rust port of `videolan/vlc` `modules/misc/inhibit/iokit-inhibit.c`.
//!
//! Upstream provenance:
//! - Source: `modules/misc/inhibit/iokit-inhibit.c` (macOS display and idle sleep inhibitor using IOKit)
//! - Copyright © 2018 VLC authors and VideoLAN (Marvin Scholz <epirat07 at gmail dot com>)
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! Because this crate targets safe, platform-independent pure Rust without FFI or
//! `unsafe` bindings, IOKit power-management assertions (`IOPMAssertion*`) are
//! abstracted behind the [`IopmBackend`] trait, with an in-memory reference
//! backend [`InMemoryIopmBackend`] and full faithful
//! preservation of VLC's inhibition flags, assertion state machine, logging
//! diagnostics, and lifecycle (`open_inhibit`, `update_inhibit`, `close_inhibit`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "macOS sleep inhibition";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "macOS screen and idle sleep inhibition";
/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "inhibit";
/// Module capability priority score (`set_capability`).
pub const MODULE_SCORE: i32 = 10;

/// Activity/assertion reason string used for display sleep inhibition (`VLC_INHIBIT_DISPLAY`).
pub const ACTIVITY_REASON_VIDEO: &str = "VLC video playback";
/// Activity/assertion reason string used for idle system sleep inhibition (`VLC_INHIBIT_SUSPEND`).
pub const ACTIVITY_REASON_AUDIO: &str = "VLC audio playback";

/// `VLC_INHIBIT_NONE`: no inhibition.
pub const VLC_INHIBIT_NONE: u32 = 0;
/// `VLC_INHIBIT_SUSPEND`: processor is in use — do not suspend.
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
/// `VLC_INHIBIT_DISPLAY`: display is in use — do not blank/lock.
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
/// `VLC_INHIBIT_AUDIO`: convenience mask for audio playback.
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
/// `VLC_INHIBIT_VIDEO`: convenience mask for video playback (implies suspend + display).
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// `IOPMAssertionID` type from `<IOKit/pwr_mgt/IOPMLib.h>`.
pub type IopmAssertionId = u32;
/// `kIOPMNullAssertionID`: sentinel representing no active assertion.
pub const K_IOPM_NULL_ASSERTION_ID: IopmAssertionId = 0;

/// `IOReturn` status code from IOKit.
pub type IoReturn = i32;
/// `kIOReturnSuccess`: IOKit success return code.
pub const K_IO_RETURN_SUCCESS: IoReturn = 0;
/// Generic IOKit error return code (`kIOReturnError`) for non-zero failure reporting.
pub const K_IO_RETURN_ERROR: IoReturn = -1;

/// `IOPMAssertionLevel` value (`kIOPMAssertionLevelOff`).
pub const K_IOPM_ASSERTION_LEVEL_OFF: u32 = 0;
/// `IOPMAssertionLevel` value (`kIOPMAssertionLevelOn`).
pub const K_IOPM_ASSERTION_LEVEL_ON: u32 = 255;

/// `kIOPMAssertPreventUserIdleDisplaySleep` assertion type name.
pub const K_IOPM_ASSERT_PREVENT_USER_IDLE_DISPLAY_SLEEP: &str = "PreventUserIdleDisplaySleep";
/// `kIOPMAssertPreventUserIdleSystemSleep` assertion type name.
pub const K_IOPM_ASSERT_PREVENT_USER_IDLE_SYSTEM_SLEEP: &str = "PreventUserIdleSystemSleep";

/// `IOPMUserActiveType` passed to `IOPMAssertionDeclareUserActivity`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum IopmUserActiveType {
    /// `kIOPMUserActiveLocal`: user is active on the local system.
    #[default]
    Local = 0,
    /// `kIOPMUserActiveRemote`: user is active from a remote connection.
    Remote = 1,
}

/// Severity level for diagnostic messages emitted by the inhibitor module
/// (`msg_Dbg`, `msg_Warn`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InhibitLogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded diagnostic log entry emitted by [`VlcInhibit`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InhibitLogEntry {
    pub level: InhibitLogLevel,
    pub message: String,
}

/// Safe Rust abstraction over macOS IOKit power-management assertion APIs
/// (`IOPMAssertionDeclareUserActivity`, `IOPMAssertionCreateWithName`, `IOPMAssertionRelease`).
pub trait IopmBackend {
    /// Mirrors `IOPMAssertionDeclareUserActivity(assertionName, userType, &assertionID)`.
    fn declare_user_activity(
        &mut self,
        assertion_name: &str,
        user_type: IopmUserActiveType,
        assertion_id: &mut IopmAssertionId,
    ) -> IoReturn;

    /// Mirrors `IOPMAssertionCreateWithName(assertionType, assertionLevel, assertionName, &assertionID)`.
    fn create_with_name(
        &mut self,
        assertion_type: &str,
        assertion_level: u32,
        assertion_name: &str,
        assertion_id: &mut IopmAssertionId,
    ) -> IoReturn;

    /// Mirrors `IOPMAssertionRelease(assertionID)`.
    fn release(&mut self, assertion_id: IopmAssertionId) -> IoReturn;
}

/// Active assertion record tracked by [`InMemoryIopmBackend`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ActiveAssertion {
    pub id: IopmAssertionId,
    pub assertion_type: String,
    pub level: u32,
    pub reason: String,
    pub user_active_type: Option<IopmUserActiveType>,
}

/// Pure-Rust in-memory IOKit power-management backend modeling assertion creation,
/// user-activity wakeups, and release semantics without OS FFI.
#[derive(Debug, Clone)]
pub struct InMemoryIopmBackend {
    next_id: IopmAssertionId,
    active: HashMap<IopmAssertionId, ActiveAssertion>,
    /// Optional fault injection for `declare_user_activity`.
    pub fail_declare_user_activity: Option<IoReturn>,
    /// Optional fault injection for `create_with_name`.
    pub fail_create_with_name: Option<IoReturn>,
    /// Optional fault injection for `release`.
    pub fail_release: Option<IoReturn>,
}

impl Default for InMemoryIopmBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryIopmBackend {
    /// Creates an empty in-memory IOKit assertion backend.
    pub fn new() -> Self {
        Self {
            next_id: 1,
            active: HashMap::new(),
            fail_declare_user_activity: None,
            fail_create_with_name: None,
            fail_release: None,
        }
    }

    /// Returns the number of currently held IOKit assertions.
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Looks up an active assertion by ID.
    pub fn get(&self, id: IopmAssertionId) -> Option<&ActiveAssertion> {
        self.active.get(&id)
    }

    fn alloc_id(&mut self) -> IopmAssertionId {
        let mut id = self.next_id;
        if id == K_IOPM_NULL_ASSERTION_ID {
            id = 1;
        }
        while self.active.contains_key(&id) || id == K_IOPM_NULL_ASSERTION_ID {
            id = id.wrapping_add(1);
        }
        self.next_id = id.wrapping_add(1);
        id
    }
}

impl IopmBackend for InMemoryIopmBackend {
    fn declare_user_activity(
        &mut self,
        assertion_name: &str,
        user_type: IopmUserActiveType,
        assertion_id: &mut IopmAssertionId,
    ) -> IoReturn {
        if let Some(err) = self.fail_declare_user_activity {
            return err;
        }
        // If reusing an existing activity assertion ID, keep/refresh it cleanly;
        // otherwise allocate a fresh non-null assertion ID.
        let id = if *assertion_id != K_IOPM_NULL_ASSERTION_ID
            && self.active.contains_key(assertion_id)
        {
            *assertion_id
        } else {
            let new_id = self.alloc_id();
            *assertion_id = new_id;
            new_id
        };
        self.active.insert(
            id,
            ActiveAssertion {
                id,
                assertion_type: "UserActivity".to_owned(),
                level: K_IOPM_ASSERTION_LEVEL_ON,
                reason: assertion_name.to_owned(),
                user_active_type: Some(user_type),
            },
        );
        K_IO_RETURN_SUCCESS
    }

    fn create_with_name(
        &mut self,
        assertion_type: &str,
        assertion_level: u32,
        assertion_name: &str,
        assertion_id: &mut IopmAssertionId,
    ) -> IoReturn {
        if let Some(err) = self.fail_create_with_name {
            return err;
        }
        let id = self.alloc_id();
        *assertion_id = id;
        self.active.insert(
            id,
            ActiveAssertion {
                id,
                assertion_type: assertion_type.to_owned(),
                level: assertion_level,
                reason: assertion_name.to_owned(),
                user_active_type: None,
            },
        );
        K_IO_RETURN_SUCCESS
    }

    fn release(&mut self, assertion_id: IopmAssertionId) -> IoReturn {
        if let Some(err) = self.fail_release {
            return err;
        }
        if assertion_id == K_IOPM_NULL_ASSERTION_ID || self.active.remove(&assertion_id).is_none() {
            return K_IO_RETURN_ERROR;
        }
        K_IO_RETURN_SUCCESS
    }
}

/// Private state matching upstream `struct vlc_inhibit_sys`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcInhibitSys {
    /// Activity `IOPMAssertionID` to wake the display if sleeping (`act_assertion_id`).
    pub act_assertion_id: IopmAssertionId,
    /// Inhibition `IOPMAssertionID` to keep display or machine from sleeping (`inh_assertion_id`).
    pub inh_assertion_id: IopmAssertionId,
}

impl VlcInhibitSys {
    /// Creates a zeroed/null assertion state (`kIOPMNullAssertionID`).
    pub const fn new() -> Self {
        Self {
            act_assertion_id: K_IOPM_NULL_ASSERTION_ID,
            inh_assertion_id: K_IOPM_NULL_ASSERTION_ID,
        }
    }
}

/// Safe Rust equivalent of `vlc_inhibit_t` bound to the macOS IOKit inhibitor module.
pub struct VlcInhibit<B: IopmBackend = InMemoryIopmBackend> {
    sys: VlcInhibitSys,
    backend: B,
    logs: Vec<InhibitLogEntry>,
}

impl<B: IopmBackend + fmt::Debug> fmt::Debug for VlcInhibit<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcInhibit")
            .field("sys", &self.sys)
            .field("backend", &self.backend)
            .field("logs_len", &self.logs.len())
            .finish()
    }
}

impl VlcInhibit<InMemoryIopmBackend> {
    /// Opens a new inhibitor instance backed by [`InMemoryIopmBackend`] (`OpenInhibit`).
    pub fn open_default() -> VlcResult<Self> {
        Self::open(InMemoryIopmBackend::new())
    }
}

impl<B: IopmBackend> VlcInhibit<B> {
    /// Opens the IOKit sleep inhibitor (`OpenInhibit`).
    pub fn open(backend: B) -> VlcResult<Self> {
        Ok(Self {
            sys: VlcInhibitSys::new(),
            backend,
            logs: Vec::new(),
        })
    }

    /// Returns a read-only view of the internal `vlc_inhibit_sys` assertion IDs.
    pub fn sys(&self) -> &VlcInhibitSys {
        &self.sys
    }

    /// Returns a read-only reference to the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Returns captured VLC log messages (`msg_Dbg` / `msg_Warn` / `msg_Err`).
    pub fn logs(&self) -> &[InhibitLogEntry] {
        &self.logs
    }

    /// Clears captured log messages.
    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }

    fn log(&mut self, level: InhibitLogLevel, message: impl Into<String>) {
        self.logs.push(InhibitLogEntry {
            level,
            message: message.into(),
        });
    }

    /// Updates the inhibition state according to `mask` (`UpdateInhibit` / `vlc_inhibit_Set`).
    ///
    /// Precedence matches upstream `iokit-inhibit.c`:
    /// 1. Any existing `inh_assertion_id` is released first.
    /// 2. If `VLC_INHIBIT_DISPLAY` is set, user activity is declared to wake the
    ///    display and `PreventUserIdleDisplaySleep` is acquired (display inhibition
    ///    implicitly prevents idle system sleep as well).
    /// 3. Else if `VLC_INHIBIT_SUSPEND` is set, `PreventUserIdleSystemSleep` is acquired.
    /// 4. Else if `mask == VLC_INHIBIT_NONE`, previous inhibition remains cleared.
    /// 5. Otherwise an unhandled mask warning is logged and `VlcError::InvalidArg` is returned.
    pub fn update_inhibit(&mut self, mask: u32) -> VlcResult<()> {
        // Release existing inhibition, if any
        if self.sys.inh_assertion_id != K_IOPM_NULL_ASSERTION_ID {
            self.log(InhibitLogLevel::Debug, "Releasing previous IOPMAssertion");
            if self.backend.release(self.sys.inh_assertion_id) != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Error,
                    "Failed releasing previous IOPMAssertion, not acquiring new one!",
                );
            }
            self.sys.inh_assertion_id = K_IOPM_NULL_ASSERTION_ID;
        }

        // Order is important here, if we prevent display sleep, it means
        // we automatically prevent idle sleep too.
        let ret: IoReturn;
        if (mask & VLC_INHIBIT_DISPLAY) == VLC_INHIBIT_DISPLAY {
            let activity_reason = ACTIVITY_REASON_VIDEO;

            self.log(InhibitLogLevel::Debug, "Inhibiting display sleep");

            // Wake up display
            ret = self.backend.declare_user_activity(
                activity_reason,
                IopmUserActiveType::Local,
                &mut self.sys.act_assertion_id,
            );
            if ret != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Warn,
                    format!("Failed to declare user activity ({ret})"),
                );
            }

            // Actual display inhibition assertion
            let create_ret = self.backend.create_with_name(
                K_IOPM_ASSERT_PREVENT_USER_IDLE_DISPLAY_SLEEP,
                K_IOPM_ASSERTION_LEVEL_ON,
                activity_reason,
                &mut self.sys.inh_assertion_id,
            );
            if create_ret != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Error,
                    format!("Failed creating IOPMAssertion ({create_ret})"),
                );
                return Err(VlcError::Generic(format!(
                    "Failed creating IOPMAssertion ({create_ret})"
                )));
            }
        } else if (mask & VLC_INHIBIT_SUSPEND) == VLC_INHIBIT_SUSPEND {
            let activity_reason = ACTIVITY_REASON_AUDIO;

            self.log(InhibitLogLevel::Debug, "Inhibiting idle sleep");

            let create_ret = self.backend.create_with_name(
                K_IOPM_ASSERT_PREVENT_USER_IDLE_SYSTEM_SLEEP,
                K_IOPM_ASSERTION_LEVEL_ON,
                activity_reason,
                &mut self.sys.inh_assertion_id,
            );
            if create_ret != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Error,
                    format!("Failed creating IOPMAssertion ({create_ret})"),
                );
                return Err(VlcError::Generic(format!(
                    "Failed creating IOPMAssertion ({create_ret})"
                )));
            }
        } else if mask == VLC_INHIBIT_NONE {
            self.log(InhibitLogLevel::Debug, "Removed previous inhibition");
            return Ok(());
        } else {
            self.log(
                InhibitLogLevel::Warn,
                format!("Unhandled inhibiton mask ({mask})"),
            );
            return Err(VlcError::InvalidArg(format!(
                "Unhandled inhibition mask ({mask})"
            )));
        }

        Ok(())
    }

    /// Releases any remaining inhibition and activity assertions (`CloseInhibit`).
    ///
    /// Safe to call more than once; subsequent calls are no-ops once all
    /// assertions have been reset to [`K_IOPM_NULL_ASSERTION_ID`].
    pub fn close(&mut self) -> VlcResult<()> {
        let mut first_err: Option<VlcError> = None;

        // Release remaining IOPMAssertion for inhibition, if any
        if self.sys.inh_assertion_id != K_IOPM_NULL_ASSERTION_ID {
            self.log(
                InhibitLogLevel::Debug,
                "Releasing remaining IOPMAssertion (inhibition)",
            );
            if self.backend.release(self.sys.inh_assertion_id) != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Warn,
                    "Failed releasing IOPMAssertion on termination",
                );
                first_err.get_or_insert_with(|| {
                    VlcError::Generic("Failed releasing IOPMAssertion on termination".to_owned())
                });
            }
            self.sys.inh_assertion_id = K_IOPM_NULL_ASSERTION_ID;
        }

        // Release remaining IOPMAssertion for activity, if any
        if self.sys.act_assertion_id != K_IOPM_NULL_ASSERTION_ID {
            self.log(
                InhibitLogLevel::Debug,
                "Releasing remaining IOPMAssertion (activity)",
            );
            if self.backend.release(self.sys.act_assertion_id) != K_IO_RETURN_SUCCESS {
                self.log(
                    InhibitLogLevel::Warn,
                    "Failed releasing IOPMAssertion on termination",
                );
                first_err.get_or_insert_with(|| {
                    VlcError::Generic("Failed releasing IOPMAssertion on termination".to_owned())
                });
            }
            self.sys.act_assertion_id = K_IOPM_NULL_ASSERTION_ID;
        }

        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

impl<B: IopmBackend> Drop for VlcInhibit<B> {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Convenience wrapper matching upstream `OpenInhibit`.
pub fn open_inhibit<B: IopmBackend>(backend: B) -> VlcResult<VlcInhibit<B>> {
    VlcInhibit::open(backend)
}

/// Convenience wrapper matching upstream `CloseInhibit`.
pub fn close_inhibit<B: IopmBackend>(ih: &mut VlcInhibit<B>) -> VlcResult<()> {
    ih.close()
}

/// Convenience wrapper matching upstream `vlc_inhibit_Set` / `UpdateInhibit`.
pub fn update_inhibit<B: IopmBackend>(ih: &mut VlcInhibit<B>, mask: u32) -> VlcResult<()> {
    ih.update_inhibit(mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_close_empty_inhibit() {
        let mut ih = VlcInhibit::open_default().expect("open_default should succeed");
        assert_eq!(ih.sys().act_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.backend().active_count(), 0);

        ih.close().expect("close on idle inhibitor should succeed");
        assert!(ih.logs().is_empty());
    }

    #[test]
    fn display_inhibition_priority_and_transition_to_audio_then_none() {
        let mut ih = open_inhibit(InMemoryIopmBackend::new()).unwrap();

        // VLC_INHIBIT_VIDEO sets both DISPLAY and SUSPEND; display must win.
        update_inhibit(&mut ih, VLC_INHIBIT_VIDEO).unwrap();
        let act_id = ih.sys().act_assertion_id;
        let inh_id = ih.sys().inh_assertion_id;
        assert_ne!(act_id, K_IOPM_NULL_ASSERTION_ID);
        assert_ne!(inh_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.backend().active_count(), 2);
        assert_eq!(
            ih.backend().get(inh_id).unwrap().assertion_type,
            K_IOPM_ASSERT_PREVENT_USER_IDLE_DISPLAY_SLEEP
        );
        assert_eq!(
            ih.backend().get(inh_id).unwrap().reason,
            ACTIVITY_REASON_VIDEO
        );
        assert_eq!(
            ih.backend().get(act_id).unwrap().user_active_type,
            Some(IopmUserActiveType::Local)
        );

        // Transition to audio-only sleep inhibition releases previous inh_assertion_id
        // and creates a system-idle sleep assertion without dropping act_assertion_id.
        update_inhibit(&mut ih, VLC_INHIBIT_AUDIO).unwrap();
        let audio_inh_id = ih.sys().inh_assertion_id;
        assert_ne!(audio_inh_id, K_IOPM_NULL_ASSERTION_ID);
        assert_ne!(audio_inh_id, inh_id);
        assert!(ih.backend().get(inh_id).is_none());
        assert_eq!(
            ih.backend().get(audio_inh_id).unwrap().assertion_type,
            K_IOPM_ASSERT_PREVENT_USER_IDLE_SYSTEM_SLEEP
        );
        assert_eq!(
            ih.backend().get(audio_inh_id).unwrap().reason,
            ACTIVITY_REASON_AUDIO
        );

        // Clearing with VLC_INHIBIT_NONE releases inhibition assertion.
        update_inhibit(&mut ih, VLC_INHIBIT_NONE).unwrap();
        assert_eq!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert!(ih.backend().get(audio_inh_id).is_none());
        // Activity assertion remains until CloseInhibit.
        assert_eq!(ih.backend().active_count(), 1);

        close_inhibit(&mut ih).unwrap();
        assert_eq!(ih.sys().act_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.backend().active_count(), 0);
    }

    #[test]
    fn unhandled_mask_releases_previous_and_warns() {
        let mut ih = VlcInhibit::open_default().unwrap();
        ih.update_inhibit(VLC_INHIBIT_AUDIO).unwrap();
        assert_ne!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);

        let err = ih.update_inhibit(0x80).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert_eq!(ih.backend().active_count(), 0);
        assert!(ih
            .logs()
            .iter()
            .any(|e| e.level == InhibitLogLevel::Warn && e.message.contains("128")));
    }

    #[test]
    fn backend_failures_are_logged_and_reported() {
        let mut backend = InMemoryIopmBackend::new();
        backend.fail_declare_user_activity = Some(-536870212);
        backend.fail_create_with_name = Some(-536870201);

        let mut ih = VlcInhibit::open(backend).unwrap();
        let err = ih.update_inhibit(VLC_INHIBIT_DISPLAY).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(ih.sys().inh_assertion_id, K_IOPM_NULL_ASSERTION_ID);
        assert!(ih
            .logs()
            .iter()
            .any(|e| e.level == InhibitLogLevel::Warn && e.message.contains("-536870212")));
        assert!(ih
            .logs()
            .iter()
            .any(|e| e.level == InhibitLogLevel::Error && e.message.contains("-536870201")));
    }
}
