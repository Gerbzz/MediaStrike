//! Pure-Rust port of `videolan/vlc` `src/darwin/thread.c`.
//!
//! Upstream provenance:
//! - Source: `src/darwin/thread.c` ("Darwin specifics for threading")
//! - Copyright (C) 2022 - VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Upstream `vlc_thread_set_name(const char *name)` delegates to Darwin's
//! `pthread_setname_np(name)`, which sets the calling thread's name in the
//! kernel/debugger up to `MAXTHREADNAMESIZE` (64 bytes including trailing NUL).
//! Because stable safe Rust does not expose post-spawn OS thread renaming,
//! this pure-Rust port models Darwin per-thread name state via safe
//! `thread_local!` storage with exact C-string NUL-boundary and 63-byte
//! Darwin length semantics, falling back to `std::thread::current().name()`.

use std::cell::RefCell;

use crate::prelude::*;

/// Darwin `MAXTHREADNAMESIZE` (64 bytes including the terminating NUL byte).
pub const DARWIN_MAX_THREAD_NAME_SIZE: usize = 64;

/// Maximum payload length in bytes for a Darwin thread name (`64 - 1 = 63`).
pub const DARWIN_MAX_THREAD_NAME_LEN: usize = DARWIN_MAX_THREAD_NAME_SIZE - 1;

thread_local! {
    static DARWIN_THREAD_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Normalizes `name` according to Darwin `pthread_setname_np(const char *)`
/// rules: stops at the first NUL character (if any) and truncates on a UTF-8
/// character boundary so the resulting byte length never exceeds
/// [`DARWIN_MAX_THREAD_NAME_LEN`].
pub fn truncate_darwin_thread_name(name: &str) -> &str {
    let c_prefix = match name.find('\0') {
        Some(idx) => &name[..idx],
        None => name,
    };

    if c_prefix.len() <= DARWIN_MAX_THREAD_NAME_LEN {
        return c_prefix;
    }

    let mut end = DARWIN_MAX_THREAD_NAME_LEN;
    while end > 0 && !c_prefix.is_char_boundary(end) {
        end -= 1;
    }
    &c_prefix[..end]
}

/// Sets the name of the calling thread (`vlc_thread_set_name`).
///
/// Mirrors `void (vlc_thread_set_name)(const char *name)` from
/// `src/darwin/thread.c`, applying Darwin's 63-byte maximum thread-name limit
/// and C-string NUL termination semantics without unsafe FFI.
pub fn vlc_thread_set_name(name: &str) {
    let normalized = truncate_darwin_thread_name(name).to_owned();
    DARWIN_THREAD_NAME.with(|slot| {
        *slot.borrow_mut() = Some(normalized);
    });
}

/// Checked variant of [`vlc_thread_set_name`] that rejects interior NUL bytes
/// or names exceeding [`DARWIN_MAX_THREAD_NAME_LEN`] bytes.
pub fn try_vlc_thread_set_name(name: &str) -> VlcResult<()> {
    if name.contains('\0') {
        return Err(VlcError::InvalidArg(
            "thread name contains interior NUL byte".to_owned(),
        ));
    }
    if name.len() > DARWIN_MAX_THREAD_NAME_LEN {
        return Err(VlcError::InvalidArg(format!(
            "thread name length {} exceeds Darwin limit {}",
            name.len(),
            DARWIN_MAX_THREAD_NAME_LEN
        )));
    }
    vlc_thread_set_name(name);
    Ok(())
}

/// Returns the calling thread's name, preferring the name set via
/// [`vlc_thread_set_name`] and falling back to `std::thread::current().name()`.
pub fn vlc_thread_get_name() -> Option<String> {
    let local = DARWIN_THREAD_NAME.with(|slot| slot.borrow().clone());
    local.or_else(|| std::thread::current().name().map(str::to_owned))
}

/// Clears any thread-local name previously recorded by [`vlc_thread_set_name`].
pub fn vlc_thread_clear_name() {
    DARWIN_THREAD_NAME.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_and_clears_calling_thread_name() {
        vlc_thread_clear_name();
        vlc_thread_set_name("vlc-darwin-worker");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-darwin-worker"));

        vlc_thread_set_name("vlc-audio-out");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-audio-out"));

        vlc_thread_clear_name();
    }

    #[test]
    fn truncates_to_darwin_limit_and_nul_boundary() {
        assert_eq!(DARWIN_MAX_THREAD_NAME_SIZE, 64);
        assert_eq!(DARWIN_MAX_THREAD_NAME_LEN, 63);

        assert_eq!(truncate_darwin_thread_name("abc\0ignored"), "abc");

        let long_ascii = "a".repeat(80);
        let truncated_ascii = truncate_darwin_thread_name(&long_ascii);
        assert_eq!(truncated_ascii.len(), DARWIN_MAX_THREAD_NAME_LEN);

        // 31 * 2 = 62 bytes of 2-byte UTF-8 chars + 3-byte '€' = 65 bytes;
        // byte index 63 splits '€', so truncation backs up to 62 bytes.
        let utf8 = "é".repeat(31) + "€";
        let truncated_utf8 = truncate_darwin_thread_name(&utf8);
        assert_eq!(truncated_utf8.len(), 62);
        assert!(truncated_utf8.is_char_boundary(truncated_utf8.len()));
    }

    #[test]
    fn checked_setter_rejects_invalid_names() {
        vlc_thread_clear_name();
        assert!(try_vlc_thread_set_name("vlc-demux").is_ok());
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-demux"));

        let err_nul = try_vlc_thread_set_name("bad\0name").unwrap_err();
        assert!(matches!(err_nul, VlcError::InvalidArg(_)));

        let too_long = "x".repeat(DARWIN_MAX_THREAD_NAME_LEN + 1);
        let err_len = try_vlc_thread_set_name(&too_long).unwrap_err();
        assert!(matches!(err_len, VlcError::InvalidArg(_)));

        vlc_thread_clear_name();
    }

    #[test]
    fn thread_names_are_isolated_per_thread() {
        vlc_thread_set_name("parent-thread");
        let handle = std::thread::Builder::new()
            .name("std-initial".to_owned())
            .spawn(|| {
                assert_eq!(vlc_thread_get_name().as_deref(), Some("std-initial"));
                vlc_thread_set_name("child-darwin");
                vlc_thread_get_name()
            })
            .expect("spawn test thread");

        let child_name = handle.join().expect("join test thread");
        assert_eq!(child_name.as_deref(), Some("child-darwin"));
        assert_eq!(vlc_thread_get_name().as_deref(), Some("parent-thread"));
        vlc_thread_clear_name();
    }
}
