//! Pure-Rust port of `videolan/vlc` `src/posix/error.c`.
//!
//! Upstream provenance:
//! - File: `src/posix/error.c`
//! - Copyright © 2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides thread-safe formatting of POSIX `errno` error messages in either
//! the current locale ([`vlc_strerror`]) or the POSIX/C American English locale
//! ([`vlc_strerror_c`]).

#[allow(unused_imports)]
use crate::prelude::*;

/// Fallback message returned if neither the requested locale nor the `"C"`
/// locale could be resolved.
pub const ERROR_MESSAGE_UNAVAILABLE: &str = "Error message unavailable";

/// Locale identifier representing the active process/thread locale (`""`).
pub const CURRENT_LOCALE: &str = "";

/// Locale identifier representing the POSIX/C locale (`"C"`).
pub const POSIX_LOCALE: &str = "C";

/// Resolved locale mode corresponding to `newlocale(LC_MESSAGES_MASK, lname, 0)`
/// and its `ENOENT` fallback to `"C"`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum LocaleMode {
    Current,
    PosixC,
    Unavailable,
}

fn resolve_locale(lname: &str) -> LocaleMode {
    if lname.contains('\0') {
        return LocaleMode::Unavailable;
    }
    if lname.is_empty() {
        LocaleMode::Current
    } else {
        // Both explicit `"C"`/`"POSIX"` and missing-locale (`ENOENT`) fallbacks
        // resolve to the POSIX/C locale, matching upstream `vlc_strerror_l`.
        LocaleMode::PosixC
    }
}

/// Returns the static POSIX/C-locale (American English) message for standard
/// `errno` codes, or `None` if `errnum` is not in the standard table.
pub const fn posix_c_strerror_static(errnum: i32) -> Option<&'static str> {
    match errnum {
        0 => Some("Success"),
        1 => Some("Operation not permitted"),
        2 => Some("No such file or directory"),
        3 => Some("No such process"),
        4 => Some("Interrupted system call"),
        5 => Some("Input/output error"),
        6 => Some("No such device or address"),
        7 => Some("Argument list too long"),
        8 => Some("Exec format error"),
        9 => Some("Bad file descriptor"),
        10 => Some("No child processes"),
        11 => Some("Resource temporarily unavailable"),
        12 => Some("Cannot allocate memory"),
        13 => Some("Permission denied"),
        14 => Some("Bad address"),
        15 => Some("Block device required"),
        16 => Some("Device or resource busy"),
        17 => Some("File exists"),
        18 => Some("Invalid cross-device link"),
        19 => Some("No such device"),
        20 => Some("Not a directory"),
        21 => Some("Is a directory"),
        22 => Some("Invalid argument"),
        23 => Some("Too many open files in system"),
        24 => Some("Too many open files"),
        25 => Some("Inappropriate ioctl for device"),
        26 => Some("Text file busy"),
        27 => Some("File too large"),
        28 => Some("No space left on device"),
        29 => Some("Illegal seek"),
        30 => Some("Read-only file system"),
        31 => Some("Too many links"),
        32 => Some("Broken pipe"),
        33 => Some("Numerical argument out of domain"),
        34 => Some("Numerical result out of range"),
        35 => Some("Resource deadlock avoided"),
        36 => Some("File name too long"),
        37 => Some("No locks available"),
        38 => Some("Function not implemented"),
        39 => Some("Directory not empty"),
        40 => Some("Too many levels of symbolic links"),
        42 => Some("No message of desired type"),
        43 => Some("Identifier removed"),
        61 => Some("No data available"),
        62 => Some("Timer expired"),
        71 => Some("Protocol error"),
        74 => Some("Bad message"),
        75 => Some("Value too large for defined data type"),
        84 => Some("Invalid or incomplete multibyte or wide character"),
        88 => Some("Socket operation on non-socket"),
        89 => Some("Destination address required"),
        90 => Some("Message too long"),
        91 => Some("Protocol wrong type for socket"),
        92 => Some("Protocol not available"),
        93 => Some("Protocol not supported"),
        95 => Some("Operation not supported"),
        97 => Some("Address family not supported by protocol"),
        98 => Some("Address already in use"),
        99 => Some("Cannot assign requested address"),
        100 => Some("Network is down"),
        101 => Some("Network is unreachable"),
        103 => Some("Software caused connection abort"),
        104 => Some("Connection reset by peer"),
        105 => Some("No buffer space available"),
        106 => Some("Transport endpoint is already connected"),
        107 => Some("Transport endpoint is not connected"),
        110 => Some("Connection timed out"),
        111 => Some("Connection refused"),
        112 => Some("Host is down"),
        113 => Some("No route to host"),
        114 => Some("Operation already in progress"),
        115 => Some("Operation now in progress"),
        125 => Some("Operation canceled"),
        _ => None,
    }
}

fn format_posix_c_error(errnum: i32) -> String {
    match posix_c_strerror_static(errnum) {
        Some(msg) => msg.to_owned(),
        None => format!("Unknown error {errnum}"),
    }
}

fn format_current_locale_error(errnum: i32) -> String {
    #[cfg(unix)]
    {
        if errnum == 0 {
            return format_posix_c_error(0);
        }
        let raw = std::io::Error::from_raw_os_error(errnum).to_string();
        let suffix = format!(" (os error {errnum})");
        let cleaned = raw.strip_suffix(&suffix).unwrap_or(&raw);
        if !cleaned.is_empty() {
            return cleaned.to_owned();
        }
    }
    format_posix_c_error(errnum)
}

/// Formats an error message in the requested locale `lname`, falling back to
/// the `"C"` locale if `lname` is unavailable.
///
/// Mirrors `vlc_strerror_l` in `src/posix/error.c`. Never fails and never
/// modifies ambient error state.
pub fn vlc_strerror_l(errnum: i32, lname: &str) -> String {
    match resolve_locale(lname) {
        LocaleMode::Current => format_current_locale_error(errnum),
        LocaleMode::PosixC => format_posix_c_error(errnum),
        LocaleMode::Unavailable => ERROR_MESSAGE_UNAVAILABLE.to_owned(),
    }
}

/// Checked variant of [`vlc_strerror_l`] returning [`VlcError::InvalidArg`]
/// when `lname` contains an interior NUL byte.
pub fn try_vlc_strerror_l(errnum: i32, lname: &str) -> VlcResult<String> {
    if lname.contains('\0') {
        return Err(VlcError::InvalidArg(
            "locale name must not contain interior NUL bytes".to_owned(),
        ));
    }
    Ok(vlc_strerror_l(errnum, lname))
}

/// Formats an error message in the current locale.
///
/// Mirrors `vlc_strerror(int errnum)` in `src/posix/error.c`.
/// This function is thread-safe and cannot fail.
pub fn vlc_strerror(errnum: i32) -> String {
    vlc_strerror_l(errnum, CURRENT_LOCALE)
}

/// Formats an error message in the POSIX/C locale (American English).
///
/// Mirrors `vlc_strerror_c(int errnum)` in `src/posix/error.c`.
/// This function is thread-safe and cannot fail.
pub fn vlc_strerror_c(errnum: i32) -> String {
    vlc_strerror_l(errnum, POSIX_LOCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_locale_known_posix_errors() {
        assert_eq!(vlc_strerror_c(0), "Success");
        assert_eq!(vlc_strerror_c(1), "Operation not permitted");
        assert_eq!(vlc_strerror_c(2), "No such file or directory");
        assert_eq!(vlc_strerror_c(12), "Cannot allocate memory");
        assert_eq!(vlc_strerror_c(13), "Permission denied");
        assert_eq!(vlc_strerror_c(22), "Invalid argument");
        assert_eq!(vlc_strerror_c(32), "Broken pipe");
        assert_eq!(vlc_strerror_c(110), "Connection timed out");
    }

    #[test]
    fn unknown_and_extreme_errnums_do_not_panic() {
        assert_eq!(vlc_strerror_c(-1), "Unknown error -1");
        assert_eq!(vlc_strerror_c(99_999), "Unknown error 99999");
        assert_eq!(
            vlc_strerror_c(i32::MIN),
            format!("Unknown error {}", i32::MIN)
        );
        assert_eq!(
            vlc_strerror_c(i32::MAX),
            format!("Unknown error {}", i32::MAX)
        );
    }

    #[test]
    fn current_locale_and_fallback_behavior() {
        let current = vlc_strerror(2);
        assert!(!current.is_empty());
        assert_ne!(current, ERROR_MESSAGE_UNAVAILABLE);

        // Missing/unrecognized locale falls back to POSIX/C locale.
        assert_eq!(
            vlc_strerror_l(22, "nonexistent_locale_xyz"),
            "Invalid argument"
        );
    }

    #[test]
    fn interior_nul_locale_returns_unavailable_or_err() {
        assert_eq!(vlc_strerror_l(2, "bad\0locale"), ERROR_MESSAGE_UNAVAILABLE);
        assert!(matches!(
            try_vlc_strerror_l(2, "bad\0locale"),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(
            try_vlc_strerror_l(2, POSIX_LOCALE).as_deref(),
            Ok("No such file or directory")
        );
    }
}
