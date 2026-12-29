//! Pure-Rust port of `videolan/vlc` `include/vlc_xlib.h` (initialization of Xlib).
//!
//! Upstream file: `include/vlc_xlib.h`
//! Copyright (C) 2010 Rémi Denis-Courmont
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Upstream header guard constant (`#define VLC_XLIB_H 1`).
pub const VLC_XLIB_H: u32 = 1;

/// Inherited VLC boolean configuration variable name checked by [`vlc_xlib_init`].
pub const VLC_XLIB_VAR_NAME: &str = "xlib";

/// CLI flag suggested when LibVLC detects Xlib already in use without thread support.
pub const VLC_XLIB_NO_XLIB_FLAG: &str = "--no-xlib";

/// Error message logged via `msg_Err` when Xlib thread initialization fails.
pub const VLC_XLIB_ERR_NOT_INITIALIZED: &str = "Xlib not initialized for threads";

/// Process-wide mutex mirroring `VLC_XLIB_MUTEX` used by `vlc_global_lock` / `vlc_global_unlock`.
///
/// `XInitThreads()` can be called multiple times, but it is not reentrant, so
/// concurrent callers are serialized by this global lock.
static VLC_XLIB_MUTEX: Mutex<XlibGlobalState> = Mutex::new(XlibGlobalState::new());

/// Simulated or probed Xlib internal thread-safety state corresponding to
/// `_Xglobal_lock` and `_XErrorFunction` in `<X11/Xlibint.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XlibGlobalState {
    /// Mirrors `_Xglobal_lock != NULL` (Xlib thread locking has been initialized).
    pub xglobal_lock_initialized: bool,
    /// Mirrors `_XErrorFunction != NULL` (Xlib is already actively in use).
    pub xerror_function_set: bool,
    /// Whether `XInitThreads()` succeeds when invoked.
    pub xinit_threads_supported: bool,
    /// Number of times `XInitThreads()` has been invoked successfully.
    pub init_call_count: u64,
}

impl Default for XlibGlobalState {
    fn default() -> Self {
        Self::new()
    }
}

impl XlibGlobalState {
    /// Creates a fresh Xlib runtime state with thread support available and uninitialized.
    pub const fn new() -> Self {
        Self {
            xglobal_lock_initialized: false,
            xerror_function_set: false,
            xinit_threads_supported: true,
            init_call_count: 0,
        }
    }

    /// Returns `true` when Xlib is already in use without thread initialization
    /// (`_Xglobal_lock == NULL && _XErrorFunction != NULL`).
    pub const fn is_unthreaded_and_in_use(&self) -> bool {
        !self.xglobal_lock_initialized && self.xerror_function_set
    }

    /// Models `XInitThreads()`: initializes `_Xglobal_lock` if supported.
    pub fn x_init_threads(&mut self) -> bool {
        if !self.xinit_threads_supported {
            return false;
        }
        self.xglobal_lock_initialized = true;
        self.init_call_count = self.init_call_count.saturating_add(1);
        true
    }
}

/// Result of a [`vlc_xlib_init_with_state`] invocation including captured diagnostics.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XlibInitReport {
    /// Whether Xlib thread initialization succeeded (`true`) or failed / was disabled (`false`).
    pub ok: bool,
    /// Optional diagnostic written to `stderr` when Xlib was already in use without threads.
    pub stderr_warning: Option<String>,
    /// Optional error passed to `msg_Err(obj, "Xlib not initialized for threads")`.
    pub object_error: Option<String>,
}

/// Minimal safe representation of a `vlc_object_t` context for variable lookup
/// (`var_InheritBool`) and error reporting (`msg_Err`).
pub trait VlcXlibObject {
    /// Looks up a boolean variable by name (`var_InheritBool`), defaulting to `false`
    /// if absent or not a boolean.
    fn var_inherit_bool(&self, name: &str) -> bool;

    /// Records an error message (`msg_Err`).
    fn msg_err(&mut self, msg: &str);
}

/// Concrete in-memory VLC object context storing inherited variables and emitted errors.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XlibObjectContext {
    pub vars: HashMap<String, VlcValue>,
    pub errors: Vec<String>,
}

impl XlibObjectContext {
    /// Creates an empty object context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an object context with `"xlib"` pre-populated.
    pub fn with_xlib_enabled(enabled: bool) -> Self {
        let mut ctx = Self::new();
        ctx.set_var(VLC_XLIB_VAR_NAME, VlcValue::Bool(enabled));
        ctx
    }

    /// Inserts or replaces a variable on this object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Translates the latest error into a [`VlcError`] if initialization failed.
    pub fn last_error(&self) -> Option<VlcError> {
        self.errors.last().cloned().map(VlcError::Generic)
    }
}

impl VlcXlibObject for XlibObjectContext {
    fn var_inherit_bool(&self, name: &str) -> bool {
        match self.vars.get(name) {
            Some(VlcValue::Bool(v)) => *v,
            Some(VlcValue::Int(v)) => *v != 0,
            _ => false,
        }
    }

    fn msg_err(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
    }
}

/// Acquires the global Xlib initialization lock (`vlc_global_lock(VLC_XLIB_MUTEX)`).
pub fn vlc_xlib_global_lock() -> MutexGuard<'static, XlibGlobalState> {
    VLC_XLIB_MUTEX
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Formats the upstream diagnostic printed to `stderr` when `_Xglobal_lock == NULL`
/// and `_XErrorFunction != NULL`.
pub fn format_unthreaded_xlib_warning(file: &str, line: u32, func: &str) -> String {
    format!(
        "{file}:{line}:{func}: Xlib not initialized for threads.\n\
         This process is probably using LibVLC incorrectly.\n\
         Pass \"{VLC_XLIB_NO_XLIB_FLAG}\" to libvlc_new() to fix this.\n"
    )
}

/// Initializes Xlib thread support against an explicit [`XlibGlobalState`] instance.
///
/// Mirrors `vlc_xlib_init(vlc_object_t *obj)` in `include/vlc_xlib.h` while allowing
/// deterministic inspection of all state transitions and diagnostics.
pub fn vlc_xlib_init_with_state<O: VlcXlibObject>(
    obj: &mut O,
    state: &mut XlibGlobalState,
    emit_stderr: bool,
) -> XlibInitReport {
    if !obj.var_inherit_bool(VLC_XLIB_VAR_NAME) {
        return XlibInitReport {
            ok: false,
            stderr_warning: None,
            object_error: None,
        };
    }

    let mut ok = false;
    let mut stderr_warning = None;

    if state.is_unthreaded_and_in_use() {
        let warning = format_unthreaded_xlib_warning(file!(), line!(), "vlc_xlib_init");
        if emit_stderr {
            eprint!("{warning}");
        }
        stderr_warning = Some(warning);
    } else if state.x_init_threads() {
        ok = true;
    }

    let object_error = if !ok {
        obj.msg_err(VLC_XLIB_ERR_NOT_INITIALIZED);
        Some(VLC_XLIB_ERR_NOT_INITIALIZED.to_string())
    } else {
        None
    };

    XlibInitReport {
        ok,
        stderr_warning,
        object_error,
    }
}

/// Safe pure-Rust port of `vlc_xlib_init(vlc_object_t *obj)`.
///
/// Checks `var_InheritBool(obj, "xlib")`, serializes access with `VLC_XLIB_MUTEX`,
/// detects prior unthreaded Xlib usage, initializes thread support if safe, and logs
/// an error on `obj` if Xlib thread initialization did not succeed.
pub fn vlc_xlib_init<O: VlcXlibObject>(obj: &mut O) -> bool {
    if !obj.var_inherit_bool(VLC_XLIB_VAR_NAME) {
        return false;
    }

    let mut state = vlc_xlib_global_lock();
    let report = vlc_xlib_init_with_state(obj, &mut state, true);
    drop(state);

    report.ok
}

/// Convenience wrapper returning a [`VlcResult<()>`] from [`vlc_xlib_init`].
pub fn vlc_xlib_init_checked<O: VlcXlibObject>(obj: &mut O) -> VlcResult<()> {
    if vlc_xlib_init(obj) {
        Ok(())
    } else if !obj.var_inherit_bool(VLC_XLIB_VAR_NAME) {
        Err(VlcError::Unsupported(
            "xlib disabled via configuration".to_string(),
        ))
    } else {
        Err(VlcError::Generic(VLC_XLIB_ERR_NOT_INITIALIZED.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_xlib_variable_returns_false_without_error_or_init() {
        let mut obj = XlibObjectContext::with_xlib_enabled(false);
        let mut state = XlibGlobalState::new();

        let report = vlc_xlib_init_with_state(&mut obj, &mut state, false);

        assert!(!report.ok);
        assert!(report.stderr_warning.is_none());
        assert!(report.object_error.is_none());
        assert!(obj.errors.is_empty());
        assert!(!state.xglobal_lock_initialized);
        assert_eq!(state.init_call_count, 0);
    }

    #[test]
    fn enabled_xlib_initializes_threads_and_allows_reentrant_calls() {
        let mut obj = XlibObjectContext::with_xlib_enabled(true);
        let mut state = XlibGlobalState::new();

        let first = vlc_xlib_init_with_state(&mut obj, &mut state, false);
        assert!(first.ok);
        assert!(first.stderr_warning.is_none());
        assert!(first.object_error.is_none());
        assert!(state.xglobal_lock_initialized);
        assert_eq!(state.init_call_count, 1);

        // Even if an error handler is later installed, _Xglobal_lock is initialized so
        // subsequent calls to XInitThreads() remain valid.
        state.xerror_function_set = true;
        let second = vlc_xlib_init_with_state(&mut obj, &mut state, false);
        assert!(second.ok);
        assert!(second.stderr_warning.is_none());
        assert_eq!(state.init_call_count, 2);
        assert!(obj.errors.is_empty());
    }

    #[test]
    fn unthreaded_xlib_already_in_use_emits_diagnostic_and_object_error() {
        let mut obj = XlibObjectContext::with_xlib_enabled(true);
        let mut state = XlibGlobalState {
            xglobal_lock_initialized: false,
            xerror_function_set: true,
            xinit_threads_supported: true,
            init_call_count: 0,
        };

        let report = vlc_xlib_init_with_state(&mut obj, &mut state, false);

        assert!(!report.ok);
        let warning = report
            .stderr_warning
            .expect("expected LibVLC misuse diagnostic");
        assert!(warning.contains("Xlib not initialized for threads."));
        assert!(warning.contains("Pass \"--no-xlib\" to libvlc_new() to fix this."));
        assert_eq!(
            report.object_error.as_deref(),
            Some(VLC_XLIB_ERR_NOT_INITIALIZED)
        );
        assert_eq!(obj.errors, vec![VLC_XLIB_ERR_NOT_INITIALIZED]);
        assert_eq!(state.init_call_count, 0);
    }

    #[test]
    fn xinit_threads_failure_logs_object_error() {
        let mut obj = XlibObjectContext::with_xlib_enabled(true);
        let mut state = XlibGlobalState {
            xglobal_lock_initialized: false,
            xerror_function_set: false,
            xinit_threads_supported: false,
            init_call_count: 0,
        };

        let report = vlc_xlib_init_with_state(&mut obj, &mut state, false);

        assert!(!report.ok);
        assert!(report.stderr_warning.is_none());
        assert_eq!(
            report.object_error.as_deref(),
            Some(VLC_XLIB_ERR_NOT_INITIALIZED)
        );
        assert_eq!(
            obj.last_error(),
            Some(VlcError::Generic(VLC_XLIB_ERR_NOT_INITIALIZED.to_string()))
        );
    }

    #[test]
    fn global_vlc_xlib_init_and_checked_wrapper_work() {
        let mut disabled_obj = XlibObjectContext::new();
        assert!(!vlc_xlib_init(&mut disabled_obj));
        assert!(matches!(
            vlc_xlib_init_checked(&mut disabled_obj),
            Err(VlcError::Unsupported(_))
        ));

        let mut enabled_obj = XlibObjectContext::with_xlib_enabled(true);
        assert!(vlc_xlib_init(&mut enabled_obj));
        assert_eq!(vlc_xlib_init_checked(&mut enabled_obj), Ok(()));
    }
}
