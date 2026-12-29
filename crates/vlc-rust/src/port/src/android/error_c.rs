//! Pure-Rust port of `videolan/vlc` `src/android/error.c`.
//!
//! Upstream provenance:
//! - File: `src/android/error.c` — Android error messages formatting
//! - Copyright © 2014 Edward Wang
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides thread-safe OS error number formatting (`vlc_strerror` and
//! `vlc_strerror_c`) backed by a thread-local fixed-capacity buffer matching
//! upstream's `android_buf[100]` semantics, without `unsafe` or C FFI.

use std::cell::RefCell;
use std::io;

use crate::prelude::*;

/// Fixed capacity (in bytes, including the trailing NUL byte) of the
/// thread-local Android `strerror_r` buffer in `src/android/error.c`.
pub const ANDROID_STRERROR_BUF_LEN: usize = 100;

thread_local! {
    static ANDROID_BUF: RefCell<[u8; ANDROID_STRERROR_BUF_LEN]> =
        const { RefCell::new([0u8; ANDROID_STRERROR_BUF_LEN]) };
}

/// Format an OS error number (`errnum`) using the standard/C locale message.
///
/// Mirrors `vlc_strerror(int errnum)` in `src/android/error.c`, which delegates
/// directly to `vlc_strerror_c`.
pub fn vlc_strerror(errnum: i32) -> String {
    vlc_strerror_c(errnum)
}

/// Format an OS error number (`errnum`) into a thread-local
/// [`ANDROID_STRERROR_BUF_LEN`]-byte NUL-terminated buffer and return the
/// resulting message.
///
/// Mirrors `vlc_strerror_c(int errnum)` in `src/android/error.c`. Messages
/// longer than `ANDROID_STRERROR_BUF_LEN - 1` bytes are truncated cleanly on a
/// valid UTF-8 character boundary.
pub fn vlc_strerror_c(errnum: i32) -> String {
    ANDROID_BUF.with(|cell| {
        let mut buf = cell.borrow_mut();
        let len = vlc_strerror_r(errnum, &mut *buf).unwrap_or(0);
        std::str::from_utf8(&buf[..len])
            .map(str::to_owned)
            .unwrap_or_default()
    })
}

/// Format an OS error number (`errnum`) into `buf` as a NUL-terminated UTF-8
/// string, returning the number of message bytes written (excluding the NUL
/// terminator).
///
/// Mirrors the `strerror_r(errnum, buf, buflen)` call used inside
/// `vlc_strerror_c` in `src/android/error.c`. Returns [`VlcError::InvalidArg`]
/// if `buf` is empty (no room for a NUL terminator).
pub fn vlc_strerror_r(errnum: i32, buf: &mut [u8]) -> VlcResult<usize> {
    if buf.is_empty() {
        return Err(VlcError::InvalidArg(
            "strerror buffer must have length >= 1".to_string(),
        ));
    }

    let msg = io::Error::from_raw_os_error(errnum).to_string();
    let max_payload = buf.len() - 1;
    let mut copy_len = msg.len().min(max_payload);
    while copy_len > 0 && !msg.is_char_boundary(copy_len) {
        copy_len -= 1;
    }

    buf[..copy_len].copy_from_slice(&msg.as_bytes()[..copy_len]);
    buf[copy_len] = 0;
    Ok(copy_len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlc_strerror_delegates_to_vlc_strerror_c() {
        for errnum in [0, 1, 2, 13, 22, -1, i32::MIN, i32::MAX] {
            let msg = vlc_strerror(errnum);
            let c_msg = vlc_strerror_c(errnum);
            assert_eq!(msg, c_msg);
            assert!(!msg.is_empty());
            assert!(msg.len() < ANDROID_STRERROR_BUF_LEN);
        }
    }

    #[test]
    fn vlc_strerror_r_validates_and_nul_terminates_buffer() {
        let mut empty: [u8; 0] = [];
        assert!(matches!(
            vlc_strerror_r(2, &mut empty),
            Err(VlcError::InvalidArg(_))
        ));

        let mut tiny = [0xAAu8; 1];
        assert_eq!(vlc_strerror_r(2, &mut tiny), Ok(0));
        assert_eq!(tiny[0], 0);

        for cap in 2..=16 {
            let mut small = vec![0xFFu8; cap];
            let written = vlc_strerror_r(22, &mut small).expect("cap >= 2 should succeed");
            assert!(written < cap);
            assert_eq!(small[written], 0);
            assert!(std::str::from_utf8(&small[..written]).is_ok());
        }
    }

    #[test]
    fn thread_local_buffer_matches_explicit_buffer_and_overwrites_cleanly() {
        let first = vlc_strerror_c(2);
        let second = vlc_strerror_c(0);

        let mut buf = [0x55u8; ANDROID_STRERROR_BUF_LEN];
        let n = vlc_strerror_r(2, &mut buf).expect("100-byte buffer succeeds");
        assert_eq!(std::str::from_utf8(&buf[..n]).unwrap(), first);
        assert_eq!(buf[n], 0);

        let n0 = vlc_strerror_r(0, &mut buf).expect("100-byte buffer succeeds");
        assert_eq!(std::str::from_utf8(&buf[..n0]).unwrap(), second);
        assert_eq!(buf[n0], 0);
    }
}
