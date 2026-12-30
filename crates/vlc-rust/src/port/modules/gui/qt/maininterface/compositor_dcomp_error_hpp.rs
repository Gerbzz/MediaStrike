//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_dcomp_error.hpp`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! matching the upstream `videolan/vlc` source file.

use std::error::Error;
use std::fmt;

use crate::prelude::*;

/// Win32 `HRESULT` status code representation (`LONG`, 32-bit signed integer).
pub type HResult = i32;

/// Standard Win32 success code (`S_OK`).
pub const S_OK: HResult = 0;

/// Standard Win32 alternate success code (`S_FALSE`).
pub const S_FALSE: HResult = 1;

/// Returns `true` when an `HRESULT` indicates success (`SUCCEEDED(hr)` -> `hr >= 0`).
#[inline]
pub const fn succeeded(code: HResult) -> bool {
    code >= 0
}

/// Returns `true` when an `HRESULT` indicates failure (`FAILED(hr)` -> `hr < 0`).
#[inline]
pub const fn failed(code: HResult) -> bool {
    code < 0
}

/// DirectX / DirectComposition error carrying a message and `HRESULT` code.
///
/// Mirrors `vlc::DXError` from `compositor_dcomp_error.hpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DXError {
    msg: String,
    code: HResult,
}

impl DXError {
    /// Constructs a new `DXError` with the given diagnostic message and `HRESULT` code.
    pub fn new(msg: impl Into<String>, code: HResult) -> Self {
        Self {
            msg: msg.into(),
            code,
        }
    }

    /// Returns the underlying `HRESULT` code (`DXError::code()`).
    #[inline]
    pub const fn code(&self) -> HResult {
        self.code
    }

    /// Returns the raw error message string (matching `std::runtime_error::what()`).
    #[inline]
    pub fn message(&self) -> &str {
        &self.msg
    }
}

impl fmt::Display for DXError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.msg.is_empty() {
            write!(f, "DXError (HRESULT 0x{:08X})", self.code as u32)
        } else {
            write!(f, "{} (HRESULT 0x{:08X})", self.msg, self.code as u32)
        }
    }
}

impl Error for DXError {}

impl From<DXError> for VlcError {
    fn from(err: DXError) -> Self {
        VlcError::Generic(err.to_string())
    }
}

/// Checks an `HRESULT` and returns `Err(DXError)` with `msg` if `FAILED(code)`.
///
/// Mirrors `vlc::HR(HRESULT hr, const std::string& msg)` and
/// `vlc::HR(HRESULT hr, const char* msg)`.
#[inline]
pub fn hr(code: HResult, msg: impl Into<String>) -> Result<(), DXError> {
    if failed(code) {
        Err(DXError::new(msg, code))
    } else {
        Ok(())
    }
}

/// Checks an `HRESULT` with an empty default message (`msg = ""`).
///
/// Mirrors `vlc::HR(HRESULT hr, const char* msg = "")`.
#[inline]
pub fn hr_default(code: HResult) -> Result<(), DXError> {
    hr(code, "")
}

/// Checks an `HRESULT` and maps any failure into [`VlcResult`].
#[inline]
pub fn hr_vlc(code: HResult, msg: impl Into<String>) -> VlcResult<()> {
    hr(code, msg).map_err(VlcError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    const E_FAIL: HResult = 0x8000_4005_u32 as i32;
    const E_INVALIDARG: HResult = 0x8007_0057_u32 as i32;

    #[test]
    fn hresult_predicates_match_win32_semantics() {
        assert!(succeeded(S_OK));
        assert!(!failed(S_OK));
        assert!(succeeded(S_FALSE));
        assert!(!failed(S_FALSE));
        assert!(succeeded(i32::MAX));
        assert!(!failed(i32::MAX));

        assert!(failed(-1));
        assert!(!succeeded(-1));
        assert!(failed(E_FAIL));
        assert!(failed(E_INVALIDARG));
        assert!(failed(i32::MIN));
    }

    #[test]
    fn dx_error_accessors_display_and_vlc_conversion() {
        let err = DXError::new("CreateTargetForHwnd failed", E_FAIL);
        assert_eq!(err.code(), E_FAIL);
        assert_eq!(err.message(), "CreateTargetForHwnd failed");
        assert_eq!(
            err.to_string(),
            "CreateTargetForHwnd failed (HRESULT 0x80004005)"
        );

        let vlc_err: VlcError = err.into();
        assert_eq!(
            vlc_err,
            VlcError::Generic("CreateTargetForHwnd failed (HRESULT 0x80004005)".to_string())
        );

        let empty = DXError::new("", E_INVALIDARG);
        assert_eq!(empty.message(), "");
        assert_eq!(empty.to_string(), "DXError (HRESULT 0x80070057)");
    }

    #[test]
    fn hr_checks_return_ok_on_success_and_err_on_failure() {
        assert!(hr(S_OK, "ok").is_ok());
        assert!(hr(S_FALSE, String::from("s_false")).is_ok());
        assert!(hr_default(S_OK).is_ok());
        assert!(hr_default(42).is_ok());

        let err_str = hr(E_FAIL, "device lost").unwrap_err();
        assert_eq!(err_str.code(), E_FAIL);
        assert_eq!(err_str.message(), "device lost");

        let err_string = hr(E_INVALIDARG, String::from("bad arg")).unwrap_err();
        assert_eq!(err_string.code(), E_INVALIDARG);
        assert_eq!(err_string.message(), "bad arg");

        let err_default = hr_default(E_FAIL).unwrap_err();
        assert_eq!(err_default.code(), E_FAIL);
        assert_eq!(err_default.message(), "");

        assert!(hr_vlc(S_OK, "ok").is_ok());
        assert!(matches!(
            hr_vlc(E_FAIL, "dcomp fail"),
            Err(VlcError::Generic(_))
        ));
    }
}
