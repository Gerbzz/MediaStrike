//! Pure-Rust port of `videolan/vlc` `src/win32/error.c`:
//! DOS/CRT and Winsock error messages formatting.
//!
//! Upstream provenance:
//! - Source: `src/win32/error.c`
//! - Copyright © 2006-2013 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Windows Sockets base error code (`WSABASEERR`).
pub const WSABASEERR: i32 = 10_000;

/// Windows Sockets error constants (`<winerror.h>` / `<winsock2.h>`).
pub const WSAEINTR: i32 = 10_004;
pub const WSAEBADF: i32 = 10_009;
pub const WSAEACCES: i32 = 10_013;
pub const WSAEFAULT: i32 = 10_014;
pub const WSAEINVAL: i32 = 10_022;
pub const WSAEMFILE: i32 = 10_024;
pub const WSAEWOULDBLOCK: i32 = 10_035;
pub const WSAEINPROGRESS: i32 = 10_036;
pub const WSAEALREADY: i32 = 10_037;
pub const WSAENOTSOCK: i32 = 10_038;
pub const WSAEDESTADDRREQ: i32 = 10_039;
pub const WSAEMSGSIZE: i32 = 10_040;
pub const WSAEPROTOTYPE: i32 = 10_041;
pub const WSAENOPROTOOPT: i32 = 10_042;
pub const WSAEPROTONOSUPPORT: i32 = 10_043;
pub const WSAESOCKTNOSUPPORT: i32 = 10_044;
pub const WSAEOPNOTSUPP: i32 = 10_045;
pub const WSAEPFNOSUPPORT: i32 = 10_046;
pub const WSAEAFNOSUPPORT: i32 = 10_047;
pub const WSAEADDRINUSE: i32 = 10_048;
pub const WSAEADDRNOTAVAIL: i32 = 10_049;
pub const WSAENETDOWN: i32 = 10_050;
pub const WSAENETUNREACH: i32 = 10_051;
pub const WSAENETRESET: i32 = 10_052;
pub const WSAECONNABORTED: i32 = 10_053;
pub const WSAECONNRESET: i32 = 10_054;
pub const WSAENOBUFS: i32 = 10_055;
pub const WSAEISCONN: i32 = 10_056;
pub const WSAENOTCONN: i32 = 10_057;
pub const WSAESHUTDOWN: i32 = 10_058;
pub const WSAETOOMANYREFS: i32 = 10_059;
pub const WSAETIMEDOUT: i32 = 10_060;
pub const WSAECONNREFUSED: i32 = 10_061;
pub const WSAELOOP: i32 = 10_062;
pub const WSAENAMETOOLONG: i32 = 10_063;
pub const WSAEHOSTDOWN: i32 = 10_064;
pub const WSAEHOSTUNREACH: i32 = 10_065;
pub const WSAENOTEMPTY: i32 = 10_066;
pub const WSAEPROCLIM: i32 = 10_067;
pub const WSAEUSERS: i32 = 10_068;
pub const WSAEDQUOT: i32 = 10_069;
pub const WSAESTALE: i32 = 10_070;
pub const WSAEREMOTE: i32 = 10_071;
pub const WSA_INVALID_PARAMETER: i32 = 87;
pub const WSASYSNOTREADY: i32 = 10_091;
pub const WSAVERNOTSUPPORTED: i32 = 10_092;
pub const WSANOTINITIALISED: i32 = 10_093;
pub const WSAEDISCON: i32 = 10_101;
pub const WSAENOMORE: i32 = 10_102;
pub const WSAECANCELLED: i32 = 10_103;
pub const WSAEINVALIDPROCTABLE: i32 = 10_104;
pub const WSAEINVALIDPROVIDER: i32 = 10_105;
pub const WSAEPROVIDERFAILEDINIT: i32 = 10_106;
pub const WSASYSCALLFAILURE: i32 = 10_107;
pub const WSASERVICE_NOT_FOUND: i32 = 10_108;
pub const WSATYPE_NOT_FOUND: i32 = 10_109;
pub const WSA_E_NO_MORE: i32 = 10_110;
pub const WSA_E_CANCELLED: i32 = 10_111;
pub const WSAEREFUSED: i32 = 10_112;
pub const WSAHOST_NOT_FOUND: i32 = 11_001;
pub const WSATRY_AGAIN: i32 = 11_002;
pub const WSANO_RECOVERY: i32 = 11_003;
pub const WSANO_DATA: i32 = 11_004;
pub const WSA_QOS_RECEIVERS: i32 = 11_005;
pub const WSA_QOS_SENDERS: i32 = 11_006;
pub const WSA_QOS_NO_SENDERS: i32 = 11_007;
pub const WSA_QOS_NO_RECEIVERS: i32 = 11_008;
pub const WSA_QOS_REQUEST_CONFIRMED: i32 = 11_009;
pub const WSA_QOS_ADMISSION_FAILURE: i32 = 11_010;
pub const WSA_QOS_POLICY_FAILURE: i32 = 11_011;
pub const WSA_QOS_BAD_STYLE: i32 = 11_012;
pub const WSA_QOS_BAD_OBJECT: i32 = 11_013;
pub const WSA_QOS_TRAFFIC_CTRL_ERROR: i32 = 11_014;
pub const WSA_QOS_GENERIC_ERROR: i32 = 11_015;
pub const WSA_QOS_ESERVICETYPE: i32 = 11_016;
pub const WSA_QOS_EFLOWSPEC: i32 = 11_017;
pub const WSA_QOS_EPROVSPECBUF: i32 = 11_018;
pub const WSA_QOS_EFILTERSTYLE: i32 = 11_019;
pub const WSA_QOS_EFILTERTYPE: i32 = 11_020;
pub const WSA_QOS_EFILTERCOUNT: i32 = 11_021;
pub const WSA_QOS_EOBJLENGTH: i32 = 11_022;
pub const WSA_QOS_EFLOWCOUNT: i32 = 11_023;
pub const WSA_QOS_EUNKNOWNPSOBJ: i32 = 11_024;
pub const WSA_QOS_EPOLICYOBJ: i32 = 11_025;
pub const WSA_QOS_EFLOWDESC: i32 = 11_026;
pub const WSA_QOS_EPSFLOWSPEC: i32 = 11_027;
pub const WSA_QOS_EPSFILTERSPEC: i32 = 11_028;
pub const WSA_QOS_ESDMODEOBJ: i32 = 11_029;
pub const WSA_QOS_ESHAPERATEOBJ: i32 = 11_030;
pub const WSA_QOS_RESERVED_PETYPE: i32 = 11_031;

/// Standard Windows C run-time error table (`_sys_errlist` / `0.._sys_nerr`).
pub const SYS_ERRLIST: [&str; 43] = [
    "No error",
    "Operation not permitted",
    "No such file or directory",
    "No such process",
    "Interrupted function call",
    "Input/output error",
    "No such device or address",
    "Arg list too long",
    "Exec format error",
    "Bad file descriptor",
    "No child processes",
    "Resource temporarily unavailable",
    "Not enough space",
    "Permission denied",
    "Bad address",
    "Unknown error",
    "Resource device",
    "File exists",
    "Improper link",
    "No such device",
    "Not a directory",
    "Is a directory",
    "Invalid argument",
    "Too many open files in system",
    "Too many open files",
    "Inappropriate I/O control operation",
    "Unknown error",
    "File too large",
    "No space left on device",
    "Invalid seek",
    "Read-only file system",
    "Too many links",
    "Broken pipe",
    "Domain error",
    "Result too large",
    "Unknown error",
    "Resource deadlock avoided",
    "Unknown error",
    "Filename too long",
    "No locks available",
    "Function not implemented",
    "Directory not empty",
    "Illegal byte sequence",
];

/// Number of entries in [`SYS_ERRLIST`] (`_sys_nerr`).
pub const SYS_NERR: usize = SYS_ERRLIST.len();

/// Entry mapping a Winsock error code to its diagnostic message (`wsaerrmsg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WsaErrMsg {
    pub code: i32,
    pub msg: &'static str,
}

/// Static table of Winsock error messages (`wsaerrmsg[]`).
pub const WSAERRMSG: &[WsaErrMsg] = &[
    WsaErrMsg { code: WSAEINTR, msg: "Interrupted function call" },
    WsaErrMsg { code: WSAEBADF, msg: "File handle is not valid" },
    WsaErrMsg { code: WSAEACCES, msg: "Access denied" },
    WsaErrMsg { code: WSAEFAULT, msg: "Invalid memory address" },
    WsaErrMsg { code: WSAEINVAL, msg: "Invalid argument" },
    WsaErrMsg { code: WSAEMFILE, msg: "Too many open sockets" },
    WsaErrMsg { code: WSAEWOULDBLOCK, msg: "Resource temporarily unavailable" },
    WsaErrMsg { code: WSAEINPROGRESS, msg: "Operation now in progress" },
    WsaErrMsg { code: WSAEALREADY, msg: "Operation already in progress" },
    WsaErrMsg { code: WSAENOTSOCK, msg: "Non-socket handle specified" },
    WsaErrMsg { code: WSAEDESTADDRREQ, msg: "Missing destination address" },
    WsaErrMsg { code: WSAEMSGSIZE, msg: "Message too long" },
    WsaErrMsg { code: WSAEPROTOTYPE, msg: "Protocol wrong type for socket" },
    WsaErrMsg { code: WSAENOPROTOOPT, msg: "Option not supported by protocol" },
    WsaErrMsg { code: WSAEPROTONOSUPPORT, msg: "Protocol not supported" },
    WsaErrMsg { code: WSAESOCKTNOSUPPORT, msg: "Socket type not supported" },
    WsaErrMsg { code: WSAEOPNOTSUPP, msg: "Operation not supported" },
    WsaErrMsg { code: WSAEPFNOSUPPORT, msg: "Protocol family not supported" },
    WsaErrMsg { code: WSAEAFNOSUPPORT, msg: "Address family not supported by protocol family" },
    WsaErrMsg { code: WSAEADDRINUSE, msg: "Address already in use" },
    WsaErrMsg { code: WSAEADDRNOTAVAIL, msg: "Cannot assign requested address" },
    WsaErrMsg { code: WSAENETDOWN, msg: "Network is down" },
    WsaErrMsg { code: WSAENETUNREACH, msg: "Network unreachable" },
    WsaErrMsg { code: WSAENETRESET, msg: "Network dropped connection on reset" },
    WsaErrMsg { code: WSAECONNABORTED, msg: "Software caused connection abort" },
    WsaErrMsg { code: WSAECONNRESET, msg: "Connection reset by peer" },
    WsaErrMsg { code: WSAENOBUFS, msg: "No buffer space available (not enough memory)" },
    WsaErrMsg { code: WSAEISCONN, msg: "Socket is already connected" },
    WsaErrMsg { code: WSAENOTCONN, msg: "Socket is not connected" },
    WsaErrMsg { code: WSAESHUTDOWN, msg: "Cannot send after socket shutdown" },
    WsaErrMsg { code: WSAETOOMANYREFS, msg: "Too many references" },
    WsaErrMsg { code: WSAETIMEDOUT, msg: "Connection timed out" },
    WsaErrMsg { code: WSAECONNREFUSED, msg: "Connection refused by peer" },
    WsaErrMsg { code: WSAELOOP, msg: "Cannot translate name" },
    WsaErrMsg { code: WSAENAMETOOLONG, msg: "Name too long" },
    WsaErrMsg { code: WSAEHOSTDOWN, msg: "Remote host is down" },
    WsaErrMsg { code: WSAEHOSTUNREACH, msg: "No route to host (unreachable)" },
    WsaErrMsg { code: WSAENOTEMPTY, msg: "Directory not empty" },
    WsaErrMsg { code: WSAEPROCLIM, msg: "Too many processes" },
    WsaErrMsg { code: WSAEUSERS, msg: "User quota exceeded" },
    WsaErrMsg { code: WSAEDQUOT, msg: "Disk quota exceeded" },
    WsaErrMsg { code: WSAESTALE, msg: "Stale file handle reference" },
    WsaErrMsg { code: WSAEREMOTE, msg: "Item is remote" },
    WsaErrMsg { code: WSA_INVALID_PARAMETER, msg: "Invalid parameter" },
    WsaErrMsg { code: WSASYSNOTREADY, msg: "Network subsystem is unavailable (network stack not ready)" },
    WsaErrMsg { code: WSAVERNOTSUPPORTED, msg: "Winsock.dll version out of range (network stack version not supported" },
    WsaErrMsg { code: WSANOTINITIALISED, msg: "Network not initialized" },
    WsaErrMsg { code: WSAEDISCON, msg: "Graceful shutdown in progress" },
    WsaErrMsg { code: WSAENOMORE, msg: "No more results" },
    WsaErrMsg { code: WSAECANCELLED, msg: "Call has been cancelled" },
    WsaErrMsg { code: WSAEINVALIDPROCTABLE, msg: "Procedure call table is invalid" },
    WsaErrMsg { code: WSAEINVALIDPROVIDER, msg: "Service provider is invalid" },
    WsaErrMsg { code: WSAEPROVIDERFAILEDINIT, msg: "Service provider failed to initialize" },
    WsaErrMsg { code: WSASYSCALLFAILURE, msg: "System call failure" },
    WsaErrMsg { code: WSASERVICE_NOT_FOUND, msg: "Service not found" },
    WsaErrMsg { code: WSATYPE_NOT_FOUND, msg: "Class type not found" },
    WsaErrMsg { code: WSA_E_NO_MORE, msg: "No more results" },
    WsaErrMsg { code: WSA_E_CANCELLED, msg: "Call was cancelled" },
    WsaErrMsg { code: WSAEREFUSED, msg: "Database query was refused" },
    WsaErrMsg { code: WSAHOST_NOT_FOUND, msg: "Host not found" },
    WsaErrMsg { code: WSATRY_AGAIN, msg: "Nonauthoritative host not found (temporary hostname error)" },
    WsaErrMsg { code: WSANO_RECOVERY, msg: "Non-recoverable hostname error" },
    WsaErrMsg { code: WSANO_DATA, msg: "Valid name, no data record of requested type" },
    WsaErrMsg { code: WSA_QOS_RECEIVERS, msg: "QOS receivers" },
    WsaErrMsg { code: WSA_QOS_SENDERS, msg: "QOS senders" },
    WsaErrMsg { code: WSA_QOS_NO_SENDERS, msg: "No QOS senders" },
    WsaErrMsg { code: WSA_QOS_NO_RECEIVERS, msg: "QOS no receivers" },
    WsaErrMsg { code: WSA_QOS_REQUEST_CONFIRMED, msg: "QOS request confirmed" },
    WsaErrMsg { code: WSA_QOS_ADMISSION_FAILURE, msg: "QOS admission error" },
    WsaErrMsg { code: WSA_QOS_POLICY_FAILURE, msg: "QOS policy failure" },
    WsaErrMsg { code: WSA_QOS_BAD_STYLE, msg: "QOS bad style" },
    WsaErrMsg { code: WSA_QOS_BAD_OBJECT, msg: "QOS bad object" },
    WsaErrMsg { code: WSA_QOS_TRAFFIC_CTRL_ERROR, msg: "QOS traffic control error" },
    WsaErrMsg { code: WSA_QOS_GENERIC_ERROR, msg: "QOS generic error" },
    WsaErrMsg { code: WSA_QOS_ESERVICETYPE, msg: "QOS service type error" },
    WsaErrMsg { code: WSA_QOS_EFLOWSPEC, msg: "QOS flowspec error" },
    WsaErrMsg { code: WSA_QOS_EPROVSPECBUF, msg: "Invalid QOS provider buffer" },
    WsaErrMsg { code: WSA_QOS_EFILTERSTYLE, msg: "Invalid QOS filter style" },
    WsaErrMsg { code: WSA_QOS_EFILTERTYPE, msg: "Invalid QOS filter type" },
    WsaErrMsg { code: WSA_QOS_EFILTERCOUNT, msg: "Incorrect QOS filter count" },
    WsaErrMsg { code: WSA_QOS_EOBJLENGTH, msg: "Invalid QOS object length" },
    WsaErrMsg { code: WSA_QOS_EFLOWCOUNT, msg: "Incorrect QOS flow count" },
    WsaErrMsg { code: WSA_QOS_EUNKNOWNPSOBJ, msg: "Unrecognized QOS object" },
    WsaErrMsg { code: WSA_QOS_EPOLICYOBJ, msg: "Invalid QOS policy object" },
    WsaErrMsg { code: WSA_QOS_EFLOWDESC, msg: "Invalid QOS flow descriptor" },
    WsaErrMsg { code: WSA_QOS_EPSFLOWSPEC, msg: "Invalid QOS provider-specific flowspec" },
    WsaErrMsg { code: WSA_QOS_EPSFILTERSPEC, msg: "Invalid QOS provider-specific filterspec" },
    WsaErrMsg { code: WSA_QOS_ESDMODEOBJ, msg: "Invalid QOS shape discard mode object" },
    WsaErrMsg { code: WSA_QOS_ESHAPERATEOBJ, msg: "Invalid QOS shaping rate object" },
    WsaErrMsg { code: WSA_QOS_RESERVED_PETYPE, msg: "Reserved policy QOS element type" },
];

/// Formats a Windows CRT (`errno`) or Winsock (`WSAGetLastError`) error code
/// in the C/POSIX locale (`vlc_strerror_c`).
pub fn vlc_strerror_c(errnum: i32) -> &'static str {
    // C run-time errors: `(unsigned)errnum < (unsigned)_sys_nerr`
    if (errnum as u32) < (SYS_NERR as u32) {
        return SYS_ERRLIST[errnum as usize];
    }

    // Windows socket errors
    for entry in WSAERRMSG {
        if entry.code == errnum {
            return entry.msg;
        }
    }

    "Unknown error"
}

/// Formats a Windows CRT or Winsock error code (`vlc_strerror`).
pub fn vlc_strerror(errnum: i32) -> &'static str {
    vlc_strerror_c(errnum)
}

/// Converts a Windows CRT or Winsock error code into a [`VlcError`].
pub fn vlc_error_from_win32_errnum(errnum: i32) -> VlcError {
    match errnum {
        12 => VlcError::NoMem,
        2 => VlcError::NotFound(vlc_strerror_c(errnum).to_string()),
        22 | WSAEINVAL | WSA_INVALID_PARAMETER => {
            VlcError::InvalidArg(vlc_strerror_c(errnum).to_string())
        }
        WSAETIMEDOUT => VlcError::Timeout,
        _ => VlcError::Io(vlc_strerror_c(errnum).to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn crt_dos_errors_lookup() {
        assert_eq!(vlc_strerror_c(0), "No error");
        assert_eq!(vlc_strerror_c(2), "No such file or directory");
        assert_eq!(vlc_strerror_c(22), "Invalid argument");
        assert_eq!(vlc_strerror_c(42), "Illegal byte sequence");
        assert_eq!(vlc_strerror_c(43), "Unknown error");
        assert_eq!(vlc_strerror_c(-1), "Unknown error");
    }

    #[test]
    fn winsock_errors_lookup() {
        assert_eq!(vlc_strerror_c(WSAEINTR), "Interrupted function call");
        assert_eq!(vlc_strerror_c(WSAEWOULDBLOCK), "Resource temporarily unavailable");
        assert_eq!(vlc_strerror_c(WSAECONNREFUSED), "Connection refused by peer");
        assert_eq!(vlc_strerror_c(WSA_INVALID_PARAMETER), "Invalid parameter");
        assert_eq!(vlc_strerror_c(WSAHOST_NOT_FOUND), "Host not found");
        assert_eq!(vlc_strerror_c(WSA_QOS_EUNKNOWNPSOBJ), "Unrecognized QOS object");
        assert_eq!(
            vlc_strerror_c(WSA_QOS_RESERVED_PETYPE),
            "Reserved policy QOS element type"
        );
    }

    #[test]
    fn unknown_error_and_vlc_error_mapping() {
        assert_eq!(vlc_strerror_c(WSABASEERR), "Unknown error");
        assert_eq!(vlc_strerror_c(99_999), "Unknown error");
        assert_eq!(vlc_strerror_c(i32::MIN), "Unknown error");

        assert_eq!(vlc_error_from_win32_errnum(12), VlcError::NoMem);
        assert_eq!(vlc_error_from_win32_errnum(WSAETIMEDOUT), VlcError::Timeout);
        assert_eq!(
            vlc_error_from_win32_errnum(WSA_INVALID_PARAMETER),
            VlcError::InvalidArg("Invalid parameter".to_string())
        );
    }

    #[test]
    fn table_integrity_and_strerror_parity() {
        assert_eq!(WSAERRMSG.len(), 90);
        let mut seen = HashSet::new();
        for entry in WSAERRMSG {
            assert!(seen.insert(entry.code), "duplicate WSA code {}", entry.code);
            assert_eq!(vlc_strerror(entry.code), entry.msg);
            assert_eq!(vlc_strerror_c(entry.code), entry.msg);
        }
        for err in 0..(SYS_NERR as i32) {
            assert_eq!(vlc_strerror(err), vlc_strerror_c(err));
        }
    }
}
