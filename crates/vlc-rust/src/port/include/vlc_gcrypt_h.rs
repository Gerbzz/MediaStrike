//! Pure-Rust port of `videolan/vlc` `include/vlc_gcrypt.h` (VLC thread support for gcrypt).
//!
//! Upstream provenance:
//! - File: `include/vlc_gcrypt.h`
//! - Copyright (C) 2004-2010 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module mirrors the thread-safe, one-time gcrypt initialization guard
//! (`vlc_gcrypt_init`) and version check contract (`gcry_check_version`) in
//! safe pure Rust using `std::sync::Mutex` in place of `vlc_global_lock(VLC_GCRYPT_MUTEX)`.

use std::sync::Mutex;

use crate::prelude::*;

/// Pure-Rust gcrypt compatibility version reported by [`gcry_check_version`].
pub const VLC_GCRYPT_VERSION: &str = "1.10.0";

/// Initialization state tracked under [`VLC_GCRYPT_MUTEX`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GcryptInitState {
    done: bool,
    init_count: usize,
}

impl GcryptInitState {
    /// Creates an uninitialized gcrypt state.
    pub const fn new() -> Self {
        Self {
            done: false,
            init_count: 0,
        }
    }

    /// Returns `true` if one-time gcrypt initialization has completed.
    pub const fn is_done(&self) -> bool {
        self.done
    }

    /// Returns the number of times initialization actually executed (at most `1`).
    pub const fn init_count(&self) -> usize {
        self.init_count
    }

    /// Performs the guarded one-time transition corresponding to the `if (!done)`
    /// block inside upstream `vlc_gcrypt_init`.
    pub fn initialize_once(&mut self) -> &'static str {
        if !self.done {
            let ver = gcry_check_version_inner(None).unwrap_or(VLC_GCRYPT_VERSION);
            self.done = true;
            self.init_count += 1;
            ver
        } else {
            VLC_GCRYPT_VERSION
        }
    }
}

/// Process-wide global mutex corresponding to `VLC_GCRYPT_MUTEX` in `vlc_threads.h`.
pub static VLC_GCRYPT_MUTEX: Mutex<GcryptInitState> = Mutex::new(GcryptInitState::new());

/// Thread-safe, idempotent one-time gcrypt initialization (`vlc_gcrypt_init`).
///
/// Acquires [`VLC_GCRYPT_MUTEX`] and, if initialization has not yet occurred,
/// performs the equivalent of `gcry_check_version(NULL)` before marking the
/// global state as initialized.
pub fn vlc_gcrypt_init() {
    let mut state = VLC_GCRYPT_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    let _ = state.initialize_once();
}

/// Returns whether [`vlc_gcrypt_init`] has already completed.
pub fn vlc_gcrypt_is_initialized() -> bool {
    let state = VLC_GCRYPT_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    state.is_done()
}

/// Returns how many times the underlying one-time initialization ran.
pub fn vlc_gcrypt_init_count() -> usize {
    let state = VLC_GCRYPT_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    state.init_count()
}

/// Ensures gcrypt is initialized and checks whether the runtime version meets
/// `req_version` (equivalent to `gcry_check_version(req_version)`).
///
/// Passing `None` (analogous to `NULL` in C) initializes gcrypt and returns
/// `Some(VLC_GCRYPT_VERSION)`. Passing `Some(req)` returns `Some(VLC_GCRYPT_VERSION)`
/// only if `req` parses as a valid `major[.minor[.patch]]` version tuple and is
/// less than or equal to [`VLC_GCRYPT_VERSION`].
pub fn gcry_check_version(req_version: Option<&str>) -> Option<&'static str> {
    vlc_gcrypt_init();
    gcry_check_version_inner(req_version)
}

/// Ensures gcrypt is initialized and validates `req_version`, returning a
/// [`VlcResult`] error when the requested version is invalid or unsupported.
pub fn vlc_gcrypt_require_version(req_version: Option<&str>) -> VlcResult<&'static str> {
    match gcry_check_version(req_version) {
        Some(ver) => Ok(ver),
        None => {
            let requested = req_version.unwrap_or("<none>");
            Err(VlcError::Unsupported(format!(
                "gcrypt version '{requested}' is incompatible with {VLC_GCRYPT_VERSION}"
            )))
        }
    }
}

fn gcry_check_version_inner(req_version: Option<&str>) -> Option<&'static str> {
    let Some(req) = req_version else {
        return Some(VLC_GCRYPT_VERSION);
    };

    let lib_ver = parse_version_tuple(VLC_GCRYPT_VERSION)?;
    let req_ver = parse_version_tuple(req)?;
    if lib_ver >= req_ver {
        Some(VLC_GCRYPT_VERSION)
    } else {
        None
    }
}

fn parse_version_tuple(s: &str) -> Option<(u32, u32, u32)> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }

    let core = trimmed.split('-').next()?;
    let mut parts = core.split('.');

    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = match parts.next() {
        Some(p) => p.parse::<u32>().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(p) => p.parse::<u32>().ok()?,
        None => 0,
    };

    if parts.next().is_some() {
        return None;
    }

    Some((major, minor, patch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_machine_initializes_exactly_once() {
        let mut state = GcryptInitState::new();
        assert!(!state.is_done());
        assert_eq!(state.init_count(), 0);

        let first = state.initialize_once();
        assert_eq!(first, VLC_GCRYPT_VERSION);
        assert!(state.is_done());
        assert_eq!(state.init_count(), 1);

        let second = state.initialize_once();
        assert_eq!(second, VLC_GCRYPT_VERSION);
        assert!(state.is_done());
        assert_eq!(state.init_count(), 1);
    }

    #[test]
    fn global_vlc_gcrypt_init_is_thread_safe_and_idempotent() {
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..16 {
                        vlc_gcrypt_init();
                    }
                });
            }
        });

        assert!(vlc_gcrypt_is_initialized());
        assert_eq!(vlc_gcrypt_init_count(), 1);
    }

    #[test]
    fn version_check_accepts_null_and_older_versions_and_rejects_newer_or_malformed() {
        assert_eq!(gcry_check_version(None), Some(VLC_GCRYPT_VERSION));
        assert_eq!(gcry_check_version(Some("1")), Some(VLC_GCRYPT_VERSION));
        assert_eq!(gcry_check_version(Some("1.9")), Some(VLC_GCRYPT_VERSION));
        assert_eq!(
            gcry_check_version(Some(VLC_GCRYPT_VERSION)),
            Some(VLC_GCRYPT_VERSION)
        );
        assert_eq!(gcry_check_version(Some("1.10.1")), None);
        assert_eq!(gcry_check_version(Some("2.0.0")), None);
        assert_eq!(gcry_check_version(Some("")), None);
        assert_eq!(gcry_check_version(Some("1.2.3.4")), None);
        assert_eq!(gcry_check_version(Some("invalid")), None);
    }

    #[test]
    fn require_version_returns_vlc_result() {
        assert_eq!(
            vlc_gcrypt_require_version(Some("1.5.0")),
            Ok(VLC_GCRYPT_VERSION)
        );
        assert!(matches!(
            vlc_gcrypt_require_version(Some("99.0.0")),
            Err(VlcError::Unsupported(_))
        ));
    }
}
