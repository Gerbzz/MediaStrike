//! Pure-Rust port of `videolan/vlc` `src/missing.c` (missing `libvlccore` fallback symbols).
//!
//! Upstream source: `videolan/vlc` — `src/missing.c`
//! Copyright (C) 2008-2011 Rémi Denis-Courmont
//! Copyright (C) 2009-2014 VLC authors and VideoLAN
//! Copyright (C) 2025 Videolabs, VideoLAN and VLC authors (process fallback)
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).
//!
//! This module provides deterministic, memory-safe Rust equivalents for the
//! fallback/stub APIs compiled when optional VLC subsystems (`ENABLE_VLM`,
//! `UPDATE_CHECK`, `HAVE_VLC_PROCESS_SPAWN`, weak `vlc_spawn*`, or
//! `LIBVLC_USE_PTHREAD_CLEANUP` cancellation) are unavailable.

use crate::prelude::*;

/// Standard POSIX `ENOSYS` error number returned by unimplemented spawn stubs.
pub const ENOSYS: i32 = 38;

/// Indicates whether VLM (VideoLAN Manager) is compiled in (`!ENABLE_VLM` in `missing.c`).
pub const ENABLE_VLM: bool = false;

/// Indicates whether over-the-air update checks are compiled in (`!UPDATE_CHECK` in `missing.c`).
pub const UPDATE_CHECK_ENABLED: bool = false;

/// Indicates whether `vlc_process_Spawn` is natively supported (`!HAVE_VLC_PROCESS_SPAWN` in `missing.c`).
pub const HAVE_VLC_PROCESS_SPAWN: bool = false;

/// Diagnostic message emitted by `vlm_New` when VLM is disabled.
pub const VLM_NOT_COMPILED_MSG: &str = "VLM not compiled-in!";

/// Process identifier type corresponding to POSIX `pid_t`.
pub type vlc_pid_t = i32;

/// Opaque VLM manager handle (`vlm_t`).
#[derive(Debug)]
pub struct vlm_t {
    _private: (),
}

/// Idiomatic alias for [`vlm_t`].
pub type Vlm = vlm_t;

/// VLM command/response message tree node (`vlm_message_t` from `vlc_vlm.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlm_message_t {
    pub psz_name: String,
    pub psz_value: Option<String>,
    pub child: Vec<vlm_message_t>,
}

/// Idiomatic alias for [`vlm_message_t`].
pub type VlmMessage = vlm_message_t;

/// VLM state enumeration (`vlm_state_e` from `vlc_vlm.h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
#[repr(i32)]
pub enum vlm_state_e {
    #[default]
    VLM_INIT_S = 0,
    VLM_OPENING_S = 1,
    VLM_PLAYING_S = 2,
    VLM_PAUSE_S = 3,
    VLM_END_S = 4,
    VLM_ERROR_S = 5,
}

/// VLM control query identifiers (`enum vlm_query_e` from `vlc_vlm.h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum vlm_query_e {
    VLM_GET_MEDIAS = 0,
    VLM_CLEAR_MEDIAS = 1,
    VLM_ADD_MEDIA = 2,
    VLM_DEL_MEDIA = 3,
    VLM_CHANGE_MEDIA = 4,
    VLM_GET_MEDIA = 5,
    VLM_GET_MEDIA_ID = 6,
    VLM_GET_MEDIA_INSTANCES = 7,
    VLM_CLEAR_MEDIA_INSTANCES = 8,
    VLM_START_MEDIA_BROADCAST_INSTANCE = 9,
    VLM_STOP_MEDIA_INSTANCE = 10,
    VLM_PAUSE_MEDIA_INSTANCE = 11,
    VLM_GET_MEDIA_INSTANCE_TIME = 12,
    VLM_SET_MEDIA_INSTANCE_TIME = 13,
    VLM_GET_MEDIA_INSTANCE_POSITION = 14,
    VLM_SET_MEDIA_INSTANCE_POSITION = 15,
}

/// Opaque update manager handle (`update_t`).
#[derive(Debug)]
pub struct update_t {
    _private: (),
}

/// Idiomatic alias for [`update_t`].
pub type Update = update_t;

/// Release descriptor returned by the update subsystem (`update_release_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct update_release_t {
    pub i_major: i32,
    pub i_minor: i32,
    pub i_revision: i32,
    pub i_extra: i32,
    pub psz_url: String,
    pub psz_desc: String,
}

/// Idiomatic alias for [`update_release_t`].
pub type UpdateRelease = update_release_t;

/// Thread cleanup handler entry (`vlc_cleanup_t` from `vlc_threads.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct vlc_cleanup_t {
    pub label: Option<String>,
}

/// Idiomatic alias for [`vlc_cleanup_t`].
pub type VlcCleanup = vlc_cleanup_t;

/// Opaque child-process handle (`struct vlc_process` from `vlc_process.h`).
#[derive(Debug)]
pub struct vlc_process {
    _private: (),
}

/// Idiomatic alias for [`vlc_process`].
pub type VlcProcess = vlc_process;

// ============================================================================
// VLM stubs (!ENABLE_VLM)
// ============================================================================

/// Unreachable VLM control stub (`vlm_Control`).
///
/// Always traps via `unreachable!` because VLM is disabled (`ENABLE_VLM == false`)
/// and [`vlm_New`] never returns a valid [`vlm_t`] instance.
pub fn vlm_Control(_vlm: &mut vlm_t, _query: i32, _args: &[VlcValue]) -> ! {
    unreachable!("vlm_Control: {VLM_NOT_COMPILED_MSG}")
}

/// Unreachable VLM destructor stub (`vlm_Delete`).
pub fn vlm_Delete(_vlm: vlm_t) -> ! {
    unreachable!("vlm_Delete: {VLM_NOT_COMPILED_MSG}")
}

/// Unreachable VLM command execution stub (`vlm_ExecuteCommand`).
pub fn vlm_ExecuteCommand(_vlm: &mut vlm_t, _cmd: &str) -> ! {
    unreachable!("vlm_ExecuteCommand: {VLM_NOT_COMPILED_MSG}")
}

/// Unreachable VLM message tree append stub (`vlm_MessageAdd`).
pub fn vlm_MessageAdd(_a: vlm_message_t, _b: vlm_message_t) -> ! {
    unreachable!("vlm_MessageAdd: {VLM_NOT_COMPILED_MSG}")
}

/// Unreachable VLM message destructor stub (`vlm_MessageDelete`).
pub fn vlm_MessageDelete(_m: vlm_message_t) -> ! {
    unreachable!("vlm_MessageDelete: {VLM_NOT_COMPILED_MSG}")
}

/// Allocates a simple VLM message when VLM is enabled; returns `None` (`NULL`) when disabled.
pub fn vlm_MessageSimpleNew(_a: &str) -> Option<vlm_message_t> {
    None
}

/// Allocates a formatted VLM message when VLM is enabled; delegates to [`vlm_MessageSimpleNew`].
pub fn vlm_MessageNew(a: &str, _fmt: &str, _args: &[VlcValue]) -> Option<vlm_message_t> {
    vlm_MessageSimpleNew(a)
}

/// Attempts to create a VLM instance; returns `None` (`NULL`) when VLM is disabled.
pub fn vlm_New(_obj_name: Option<&str>, _file: Option<&str>) -> Option<vlm_t> {
    None
}

/// Result-returning companion for [`vlm_New`] reporting `VlcError::Unsupported`.
pub fn vlm_New_checked(obj_name: Option<&str>, file: Option<&str>) -> VlcResult<vlm_t> {
    vlm_New(obj_name, file)
        .ok_or_else(|| VlcError::Unsupported(VLM_NOT_COMPILED_MSG.to_string()))
}

// ============================================================================
// Update check stubs (!UPDATE_CHECK)
// ============================================================================

/// Attempts to create an update checker; returns `None` (`NULL`) when `UPDATE_CHECK` is disabled.
pub fn update_New(_obj_name: Option<&str>) -> Option<update_t> {
    None
}

/// Result-returning companion for [`update_New`] reporting `VlcError::Unsupported`.
pub fn update_New_checked(obj_name: Option<&str>) -> VlcResult<update_t> {
    update_New(obj_name)
        .ok_or_else(|| VlcError::Unsupported("UPDATE_CHECK not compiled-in".to_string()))
}

/// Unreachable update destructor stub (`update_Delete`).
pub fn update_Delete(_u: update_t) -> ! {
    unreachable!("update_Delete: UPDATE_CHECK not compiled-in")
}

/// Unreachable update check stub (`update_Check`).
pub fn update_Check(_u: &mut update_t, _cb: Option<fn(bool)>) -> ! {
    unreachable!("update_Check: UPDATE_CHECK not compiled-in")
}

/// Unreachable update upgrade query stub (`update_NeedUpgrade`).
pub fn update_NeedUpgrade(_u: &update_t) -> ! {
    unreachable!("update_NeedUpgrade: UPDATE_CHECK not compiled-in")
}

/// Unreachable update download stub (`update_Download`).
pub fn update_Download(_u: &mut update_t, _dir: &str) -> ! {
    unreachable!("update_Download: UPDATE_CHECK not compiled-in")
}

/// Unreachable update release getter stub (`update_GetRelease`).
pub fn update_GetRelease(_u: &update_t) -> ! {
    unreachable!("update_GetRelease: UPDATE_CHECK not compiled-in")
}

// ============================================================================
// Thread cancellation stub (LIBVLC_USE_PTHREAD_CLEANUP)
// ============================================================================

/// Unreachable thread cancellation control stub (`vlc_control_cancel`).
pub fn vlc_control_cancel(_cleaner: Option<&mut vlc_cleanup_t>) -> ! {
    unreachable!("vlc_control_cancel: unreachable when pthread cleanup is enabled")
}

// ============================================================================
// Weak process spawn stubs (HAVE_WEAK_SPAWNP)
// ============================================================================

/// Fallback `vlc_spawn` returning [`ENOSYS`] when process spawning is unavailable.
pub fn vlc_spawn(_pid: &mut vlc_pid_t, _file: &str, _fds: &[i32], _args: &[&str]) -> i32 {
    ENOSYS
}

/// Fallback `vlc_spawnp` returning [`ENOSYS`] when process spawning is unavailable.
pub fn vlc_spawnp(_pid: &mut vlc_pid_t, _path: &str, _fds: &[i32], _args: &[&str]) -> i32 {
    ENOSYS
}

/// Result-returning companion for [`vlc_spawn`] reporting `VlcError::Unsupported`.
pub fn vlc_spawn_checked(file: &str, fds: &[i32], args: &[&str]) -> VlcResult<vlc_pid_t> {
    let mut pid: vlc_pid_t = -1;
    let rc = vlc_spawn(&mut pid, file, fds, args);
    if rc == 0 {
        Ok(pid)
    } else {
        Err(VlcError::Unsupported(format!(
            "vlc_spawn unsupported (errno={rc})"
        )))
    }
}

/// Unreachable child wait stub (`vlc_waitpid`).
pub fn vlc_waitpid(_pid: vlc_pid_t) -> ! {
    unreachable!("vlc_waitpid: unreachable without vlc_spawn support")
}

// ============================================================================
// Managed process I/O stubs (!HAVE_VLC_PROCESS_SPAWN)
// ============================================================================

/// Fallback `vlc_process_Spawn` returning `None` (`NULL`) when process spawn is unavailable.
pub fn vlc_process_Spawn(_path: &str, _argv: &[&str]) -> Option<vlc_process> {
    None
}

/// Result-returning companion for [`vlc_process_Spawn`] reporting `VlcError::Unsupported`.
pub fn vlc_process_Spawn_checked(path: &str, argv: &[&str]) -> VlcResult<vlc_process> {
    vlc_process_Spawn(path, argv)
        .ok_or_else(|| VlcError::Unsupported("vlc_process_Spawn not supported".to_string()))
}

/// Unreachable process kill stub (`vlc_process_Kill`).
pub fn vlc_process_Kill(_process: &mut vlc_process) -> ! {
    unreachable!("vlc_process_Kill: HAVE_VLC_PROCESS_SPAWN disabled")
}

/// Unreachable process termination stub (`vlc_process_Terminate`).
pub fn vlc_process_Terminate(_process: vlc_process, _kill_process: bool) -> ! {
    unreachable!("vlc_process_Terminate: HAVE_VLC_PROCESS_SPAWN disabled")
}

/// Unreachable process stdout read stub (`vlc_process_fd_Read`).
pub fn vlc_process_fd_Read(
    _process: &mut vlc_process,
    _buf: &mut [u8],
    _timeout_ms: VlcTick,
) -> ! {
    unreachable!("vlc_process_fd_Read: HAVE_VLC_PROCESS_SPAWN disabled")
}

/// Unreachable process stdin write stub (`vlc_process_fd_Write`).
pub fn vlc_process_fd_Write(
    _process: &mut vlc_process,
    _buf: &[u8],
    _timeout_ms: VlcTick,
) -> ! {
    unreachable!("vlc_process_fd_Write: HAVE_VLC_PROCESS_SPAWN disabled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn vlm_stubs_return_none_when_disabled() {
        assert!(!ENABLE_VLM);
        assert!(vlm_New(Some("libvlc"), Some("vlm.conf")).is_none());
        assert_eq!(
            vlm_New_checked(None, None).unwrap_err(),
            VlcError::Unsupported(VLM_NOT_COMPILED_MSG.to_string())
        );
        assert!(vlm_MessageSimpleNew("status").is_none());
        assert!(
            vlm_MessageNew("load", "%s", &[VlcValue::String("x".to_string())]).is_none()
        );
    }

    #[test]
    fn update_and_process_spawn_return_none_when_disabled() {
        assert!(!UPDATE_CHECK_ENABLED);
        assert!(!HAVE_VLC_PROCESS_SPAWN);
        assert!(update_New(Some("qt")).is_none());
        assert!(matches!(update_New_checked(None), Err(VlcError::Unsupported(_))));

        assert!(vlc_process_Spawn("/usr/bin/env", &["env"]).is_none());
        assert!(matches!(
            vlc_process_Spawn_checked("/usr/bin/env", &["env"]),
            Err(VlcError::Unsupported(_))
        ));

        let release = update_release_t::default();
        assert_eq!(release.i_major, 0);
        assert!(release.psz_url.is_empty());
    }

    #[test]
    fn weak_spawn_stubs_return_enosys_without_mutating_pid() {
        let mut pid: vlc_pid_t = 42;
        let fds = [-1, -1, -1, -1];
        let args = ["vlc", "--version"];

        assert_eq!(vlc_spawn(&mut pid, "/bin/vlc", &fds, &args), ENOSYS);
        assert_eq!(pid, 42);
        assert_eq!(vlc_spawnp(&mut pid, "vlc", &fds, &args), ENOSYS);
        assert_eq!(pid, 42);
        assert!(matches!(
            vlc_spawn_checked("/bin/vlc", &fds, &args),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn noreturn_unreachable_stubs_trap_deterministically() {
        assert!(catch_unwind(|| {
            let mut v = vlm_t { _private: () };
            vlm_Control(&mut v, vlm_query_e::VLM_GET_MEDIAS as i32, &[]);
        })
        .is_err());

        assert!(catch_unwind(|| {
            vlm_Delete(vlm_t { _private: () });
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut v = vlm_t { _private: () };
            vlm_ExecuteCommand(&mut v, "help");
        })
        .is_err());

        assert!(catch_unwind(|| {
            vlm_MessageAdd(vlm_message_t::default(), vlm_message_t::default());
        })
        .is_err());

        assert!(catch_unwind(|| {
            vlm_MessageDelete(vlm_message_t::default());
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut u = update_t { _private: () };
            update_Check(&mut u, None);
        })
        .is_err());

        assert!(catch_unwind(|| {
            let u = update_t { _private: () };
            update_NeedUpgrade(&u);
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut u = update_t { _private: () };
            update_Download(&mut u, "/tmp");
        })
        .is_err());

        assert!(catch_unwind(|| {
            let u = update_t { _private: () };
            update_GetRelease(&u);
        })
        .is_err());

        assert!(catch_unwind(|| {
            update_Delete(update_t { _private: () });
        })
        .is_err());

        assert!(catch_unwind(AssertUnwindSafe(|| {
            let mut cleaner = vlc_cleanup_t::default();
            vlc_control_cancel(Some(&mut cleaner));
        }))
        .is_err());

        assert!(catch_unwind(|| {
            vlc_waitpid(1234);
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut p = vlc_process { _private: () };
            vlc_process_Kill(&mut p);
        })
        .is_err());

        assert!(catch_unwind(|| {
            vlc_process_Terminate(vlc_process { _private: () }, true);
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut p = vlc_process { _private: () };
            let mut buf = [0u8; 8];
            vlc_process_fd_Read(&mut p, &mut buf, vlc_tick_from_ms(10));
        })
        .is_err());

        assert!(catch_unwind(|| {
            let mut p = vlc_process { _private: () };
            vlc_process_fd_Write(&mut p, b"ping", vlc_tick_from_ms(10));
        })
        .is_err());
    }
}
