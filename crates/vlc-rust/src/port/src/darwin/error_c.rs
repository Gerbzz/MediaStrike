//! Pure-Rust port of `videolan/vlc` `src/darwin/error.c` (Darwin error messages handling).
//!
//! Upstream provenance:
//! - File: `src/darwin/error.c` from `videolan/vlc`
//! - Copyright © 2006–2013 Rémi Denis-Courmont, © 2013 Felix Paul Kühne
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! On Darwin/macOS, `vlc_strerror_c` and `vlc_strerror` avoid non-thread-safe
//! `strerror(3)` calls by looking up `errnum` directly in the immutable
//! Darwin `sys_errlist` table (`0 <= errnum < sys_nerr`) and returning
//! `"Unknown error"` for out-of-range or negative error numbers.

#[allow(unused_imports)]
use crate::prelude::*;

/// Fallback message returned when `errnum` is negative or `>= SYS_NERR`.
pub const UNKNOWN_ERROR: &str = "Unknown error";

/// Immutable Darwin/BSD `sys_errlist` table (`0..=106`), providing thread-safe
/// POSIX/C-locale error descriptions matching `src/darwin/error.c`.
pub const SYS_ERRLIST: [&str; 107] = [
    "Undefined error: 0",                       // 0
    "Operation not permitted",                  // 1: EPERM
    "No such file or directory",                // 2: ENOENT
    "No such process",                          // 3: ESRCH
    "Interrupted system call",                  // 4: EINTR
    "Input/output error",                       // 5: EIO
    "Device not configured",                    // 6: ENXIO
    "Argument list too long",                   // 7: E2BIG
    "Exec format error",                        // 8: ENOEXEC
    "Bad file descriptor",                      // 9: EBADF
    "No child processes",                       // 10: ECHILD
    "Resource deadlock avoided",                // 11: EDEADLK
    "Cannot allocate memory",                   // 12: ENOMEM
    "Permission denied",                        // 13: EACCES
    "Bad address",                              // 14: EFAULT
    "Block device required",                    // 15: ENOTBLK
    "Resource busy",                            // 16: EBUSY
    "File exists",                              // 17: EEXIST
    "Cross-device link",                        // 18: EXDEV
    "Operation not supported by device",        // 19: ENODEV
    "Not a directory",                          // 20: ENOTDIR
    "Is a directory",                           // 21: EISDIR
    "Invalid argument",                         // 22: EINVAL
    "Too many open files in system",            // 23: ENFILE
    "Too many open files",                      // 24: EMFILE
    "Inappropriate ioctl for device",           // 25: ENOTTY
    "Text file busy",                           // 26: ETXTBSY
    "File too large",                           // 27: EFBIG
    "No space left on device",                  // 28: ENOSPC
    "Illegal seek",                             // 29: ESPIPE
    "Read-only file system",                    // 30: EROFS
    "Too many links",                           // 31: EMLINK
    "Broken pipe",                              // 32: EPIPE
    "Numerical argument out of domain",         // 33: EDOM
    "Result too large",                         // 34: ERANGE
    "Resource temporarily unavailable",         // 35: EAGAIN / EWOULDBLOCK
    "Operation now in progress",                // 36: EINPROGRESS
    "Operation already in progress",            // 37: EALREADY
    "Socket operation on non-socket",           // 38: ENOTSOCK
    "Destination address required",             // 39: EDESTADDRREQ
    "Message too long",                         // 40: EMSGSIZE
    "Protocol wrong type for socket",           // 41: EPROTOTYPE
    "Protocol not available",                   // 42: ENOPROTOOPT
    "Protocol not supported",                   // 43: EPROTONOSUPPORT
    "Socket type not supported",                // 44: ESOCKTNOSUPPORT
    "Operation not supported",                  // 45: ENOTSUP
    "Protocol family not supported",            // 46: EPFNOSUPPORT
    "Address family not supported by protocol family", // 47: EAFNOSUPPORT
    "Address already in use",                   // 48: EADDRINUSE
    "Can't assign requested address",           // 49: EADDRNOTAVAIL
    "Network is down",                          // 50: ENETDOWN
    "Network is unreachable",                   // 51: ENETUNREACH
    "Network dropped connection on reset",      // 52: ENETRESET
    "Software caused connection abort",         // 53: ECONNABORTED
    "Connection reset by peer",                 // 54: ECONNRESET
    "No buffer space available",                // 55: ENOBUFS
    "Socket is already connected",              // 56: EISCONN
    "Socket is not connected",                  // 57: ENOTCONN
    "Can't send after socket shutdown",         // 58: ESHUTDOWN
    "Too many references: can't splice",        // 59: ETOOMANYREFS
    "Operation timed out",                      // 60: ETIMEDOUT
    "Connection refused",                       // 61: ECONNREFUSED
    "Too many levels of symbolic links",        // 62: ELOOP
    "File name too long",                       // 63: ENAMETOOLONG
    "Host is down",                             // 64: EHOSTDOWN
    "No route to host",                         // 65: EHOSTUNREACH
    "Directory not empty",                      // 66: ENOTEMPTY
    "Too many processes",                       // 67: EPROCLIM
    "Too many users",                           // 68: EUSERS
    "Disc quota exceeded",                      // 69: EDQUOT
    "Stale NFS file handle",                    // 70: ESTALE
    "Too many levels of remote in path",        // 71: EREMOTE
    "RPC struct is bad",                        // 72: EBADRPC
    "RPC version wrong",                        // 73: ERPCMISMATCH
    "RPC prog. not avail",                      // 74: EPROGUNAVAIL
    "Program version wrong",                    // 75: EPROGMISMATCH
    "Bad procedure for program",                // 76: EPROCUNAVAIL
    "No locks available",                       // 77: ENOLCK
    "Function not implemented",                 // 78: ENOSYS
    "Inappropriate file type or format",        // 79: EFTYPE
    "Authentication error",                     // 80: EAUTH
    "Need authenticator",                       // 81: ENEEDAUTH
    "Device power is off",                      // 82: EPWROFF
    "Device error",                             // 83: EDEVERR
    "Value too large to be stored in data type", // 84: EOVERFLOW
    "Bad executable (or shared library)",       // 85: EBADEXEC
    "Bad CPU type in executable",               // 86: EBADARCH
    "Shared library version mismatch",          // 87: ESHLIBVERS
    "Malformed Mach-o file",                    // 88: EBADMACHO
    "Operation canceled",                       // 89: ECANCELED
    "Identifier removed",                       // 90: EIDRM
    "No message of desired type",               // 91: ENOMSG
    "Illegal byte sequence",                    // 92: EILSEQ
    "Attribute not found",                      // 93: ENOATTR
    "Bad message",                              // 94: EBADMSG
    "EMULTIHOP (Reserved)",                     // 95: EMULTIHOP
    "No message available on STREAM",           // 96: ENODATA
    "ENOLINK (Reserved)",                       // 97: ENOLINK
    "No STREAM resources",                      // 98: ENOSR
    "Not a STREAM",                             // 99: ENOSTR
    "Protocol error",                           // 100: EPROTO
    "STREAM ioctl timeout",                     // 101: ETIME
    "Operation not supported on socket",        // 102: EOPNOTSUPP
    "Policy not found",                         // 103: ENOPOLICY
    "State not recoverable",                    // 104: ENOTRECOVERABLE
    "Previous owner died",                      // 105: EOWNERDEAD
    "Interface output queue is full",           // 106: EQFULL
];

/// Number of entries in `SYS_ERRLIST` (mirrors Darwin's `sys_nerr`).
pub const SYS_NERR: usize = SYS_ERRLIST.len();

/// Formats an error message in the POSIX/C locale without touching thread-unsafe `strerror()`.
///
/// Mirrors `vlc_strerror_c(int errnum)` from `src/darwin/error.c`:
/// checks `(unsigned)errnum < (unsigned)sys_nerr` and returns `SYS_ERRLIST[errnum]`
/// when in bounds, or `UNKNOWN_ERROR` (`"Unknown error"`) otherwise.
pub const fn vlc_strerror_c(errnum: i32) -> &'static str {
    let idx = errnum as u32 as usize;
    if idx < SYS_NERR {
        SYS_ERRLIST[idx]
    } else {
        UNKNOWN_ERROR
    }
}

/// Formats an error message for `errnum` on Darwin.
///
/// Mirrors `vlc_strerror(int errnum)` from `src/darwin/error.c`, which
/// delegates directly to `vlc_strerror_c(errnum)`.
pub const fn vlc_strerror(errnum: i32) -> &'static str {
    vlc_strerror_c(errnum)
}

/// Maps a Darwin `errno` value to `crate::prelude::VlcError` using `vlc_strerror_c`.
pub fn vlc_error_from_errno(errnum: i32) -> VlcError {
    match errnum {
        2 => VlcError::NotFound(vlc_strerror_c(errnum).to_string()),
        12 => VlcError::NoMem,
        22 => VlcError::InvalidArg(vlc_strerror_c(errnum).to_string()),
        45 | 78 | 102 => VlcError::Unsupported(vlc_strerror_c(errnum).to_string()),
        60 => VlcError::Timeout,
        _ => VlcError::Io(vlc_strerror_c(errnum).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_darwin_errnos_resolve_deterministically() {
        assert_eq!(vlc_strerror_c(0), "Undefined error: 0");
        assert_eq!(vlc_strerror_c(1), "Operation not permitted");
        assert_eq!(vlc_strerror_c(2), "No such file or directory");
        assert_eq!(vlc_strerror_c(12), "Cannot allocate memory");
        assert_eq!(vlc_strerror_c(22), "Invalid argument");
        assert_eq!(vlc_strerror_c(60), "Operation timed out");
        assert_eq!(vlc_strerror_c(106), "Interface output queue is full");
    }

    #[test]
    fn out_of_range_and_negative_errnos_return_unknown_error() {
        assert_eq!(vlc_strerror_c(-1), UNKNOWN_ERROR);
        assert_eq!(vlc_strerror_c(i32::MIN), UNKNOWN_ERROR);
        assert_eq!(vlc_strerror_c(SYS_NERR as i32), UNKNOWN_ERROR);
        assert_eq!(vlc_strerror_c(i32::MAX), UNKNOWN_ERROR);
    }

    #[test]
    fn vlc_strerror_matches_vlc_strerror_c_for_all_bounds() {
        for errnum in [-10, -1, 0, 1, 13, 35, 60, 106, 107, 999] {
            assert_eq!(vlc_strerror(errnum), vlc_strerror_c(errnum));
        }
    }

    #[test]
    fn vlc_error_from_errno_maps_standard_variants() {
        assert_eq!(vlc_error_from_errno(12), VlcError::NoMem);
        assert_eq!(vlc_error_from_errno(60), VlcError::Timeout);
        assert_eq!(
            vlc_error_from_errno(2),
            VlcError::NotFound("No such file or directory".to_string())
        );
        assert_eq!(
            vlc_error_from_errno(22),
            VlcError::InvalidArg("Invalid argument".to_string())
        );
        assert_eq!(
            vlc_error_from_errno(78),
            VlcError::Unsupported("Function not implemented".to_string())
        );
        assert_eq!(
            vlc_error_from_errno(-5),
            VlcError::Io(UNKNOWN_ERROR.to_string())
        );
    }
}
