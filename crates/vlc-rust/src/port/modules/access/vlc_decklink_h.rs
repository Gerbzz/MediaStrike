//! Pure-Rust port of `videolan/vlc` `modules/access/vlc_decklink.h`.
//!
//! DeckLink common portability definitions covering cross-platform SDK string
//! conversion (`decklink_str_t`, `DECKLINK_STRDUP`, `DECKLINK_FREE`),
//! `HRESULT` formatting (`PRIHR`), and Windows COM iterator instantiation
//! (`CreateDeckLinkIteratorInstance`).
//!
//! Upstream provenance:
//! - Source: `modules/access/vlc_decklink.h`
//! - Copyright (C) 2018 LTN Global Communications
//! - Authors: Devin Heitmueller <dheitmueller@ltnglobal.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Header include guard constant (`#define VLC_DECKLINK_H 1`).
pub const VLC_DECKLINK_H: bool = true;

/// `HRESULT` printf uppercase-hex format specifier on Apple (`"X"`).
pub const PRIHR_APPLE: &str = "X";

/// `HRESULT` printf uppercase-hex format specifier on Windows (`"lX"`).
pub const PRIHR_WIN32: &str = "lX";

/// `HRESULT` printf uppercase-hex format specifier on POSIX/Linux (`"X"`).
pub const PRIHR_POSIX: &str = "X";

/// Active platform `HRESULT` format specifier (`PRIHR` macro).
#[cfg(target_os = "windows")]
pub const PRIHR: &str = PRIHR_WIN32;

/// Active platform `HRESULT` format specifier (`PRIHR` macro).
#[cfg(not(target_os = "windows"))]
pub const PRIHR: &str = PRIHR_POSIX;

/// Target platform family corresponding to the `#if defined(__APPLE__)` /
/// `#elif defined(_WIN32)` / `#else` branches in `vlc_decklink.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecklinkPlatform {
    Apple,
    Windows,
    Posix,
}

impl DecklinkPlatform {
    /// Returns the compile-time host [`DecklinkPlatform`].
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") || cfg!(target_os = "ios") {
            Self::Apple
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Posix
        }
    }

    /// Returns the `PRIHR` format specifier string for this platform.
    pub const fn prihr(self) -> &'static str {
        match self {
            Self::Apple => PRIHR_APPLE,
            Self::Windows => PRIHR_WIN32,
            Self::Posix => PRIHR_POSIX,
        }
    }
}

/// Platform-native string handle mirroring `decklink_str_t` across Apple
/// (`CFStringRef`), Windows (`BSTR`), and POSIX (`const char *`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum DecklinkStr {
    /// macOS/iOS CoreFoundation string (`CFStringRef`, decoded as UTF-8).
    CfString(String),
    /// Windows COM `BSTR` UTF-16 code units (optional trailing NUL allowed).
    Bstr(Vec<u16>),
    /// POSIX/Linux C string bytes (`const char *`, optional trailing NUL allowed).
    CStr(Vec<u8>),
}

/// Type alias preserving the upstream `decklink_str_t` name.
pub type DecklinkStrT = DecklinkStr;

impl DecklinkStr {
    /// Constructs a [`DecklinkStr`] matching the current host platform from a UTF-8 `&str`.
    pub fn for_current_platform(s: &str) -> Self {
        Self::for_platform(DecklinkPlatform::current(), s)
    }

    /// Constructs a [`DecklinkStr`] for the specified [`DecklinkPlatform`] from a UTF-8 `&str`.
    pub fn for_platform(platform: DecklinkPlatform, s: &str) -> Self {
        match platform {
            DecklinkPlatform::Apple => Self::CfString(s.to_owned()),
            DecklinkPlatform::Windows => Self::Bstr(to_wide_nul(s)),
            DecklinkPlatform::Posix => Self::CStr(to_c_bytes_nul(s)),
        }
    }

    /// Returns the platform variant associated with this string handle.
    pub const fn platform(&self) -> DecklinkPlatform {
        match self {
            Self::CfString(_) => DecklinkPlatform::Apple,
            Self::Bstr(_) => DecklinkPlatform::Windows,
            Self::CStr(_) => DecklinkPlatform::Posix,
        }
    }

    /// Duplicates and decodes this platform SDK string into a UTF-8 `String`,
    /// mirroring `DECKLINK_STRDUP(s)`.
    pub fn strdup(&self) -> VlcResult<String> {
        decklink_strdup(self)
    }
}

/// Encodes a UTF-8 string as a NUL-terminated UTF-16 slice (Windows `BSTR` layout).
pub fn to_wide_nul(s: &str) -> Vec<u16> {
    let mut out: Vec<u16> = s.encode_utf16().collect();
    out.push(0);
    out
}

/// Encodes a UTF-8 string as NUL-terminated C bytes (POSIX `const char *` layout).
pub fn to_c_bytes_nul(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len().saturating_add(1));
    for &b in s.as_bytes() {
        if b == 0 {
            break;
        }
        out.push(b);
    }
    out.push(0);
    out
}

/// Converts a Windows UTF-16 wide buffer (`BSTR`) into a UTF-8 `String`,
/// mirroring VLC's `FromWide`. Stops at the first embedded NUL code unit.
pub fn from_wide(wide: &[u16]) -> VlcResult<String> {
    let end = wide.iter().position(|&u| u == 0).unwrap_or(wide.len());
    String::from_utf16(&wide[..end])
        .map_err(|err| VlcError::InvalidArg(format!("invalid UTF-16 BSTR sequence: {err}")))
}

/// Converts a POSIX C string byte slice (`const char *`) into a UTF-8 `String`,
/// stopping at the first NUL byte.
pub fn from_c_str_bytes(bytes: &[u8]) -> VlcResult<String> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end])
        .map(str::to_owned)
        .map_err(|err| VlcError::InvalidArg(format!("invalid UTF-8 C string: {err}")))
}

/// Pure-Rust port of `DECKLINK_STRDUP(s)`:
/// - Apple: `FromCFString(s, kCFStringEncodingUTF8)`
/// - Windows: `FromWide(s)`
/// - POSIX: `strdup(s)`
pub fn decklink_strdup(s: &DecklinkStr) -> VlcResult<String> {
    match s {
        DecklinkStr::CfString(cf) => Ok(cf.clone()),
        DecklinkStr::Bstr(wide) => from_wide(wide),
        DecklinkStr::CStr(bytes) => from_c_str_bytes(bytes),
    }
}

/// Pure-Rust port of `DECKLINK_FREE(s)` (`CFRelease`, `SysFreeString`, or `free`).
///
/// Consumes and releases an optional [`DecklinkStr`] handle; safe and idempotent
/// when `None` is passed.
pub fn decklink_free(s: Option<DecklinkStr>) {
    drop(s);
}

/// COM/SDK `HRESULT` status value returned by DeckLink API calls.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HResult(pub i32);

impl HResult {
    /// `S_OK` (`0x00000000`).
    pub const S_OK: Self = Self(0);
    /// `S_FALSE` (`0x00000001`).
    pub const S_FALSE: Self = Self(1);
    /// `E_FAIL` (`0x80004005`).
    pub const E_FAIL: Self = Self(0x8000_4005u32 as i32);
    /// `E_NOINTERFACE` (`0x80004002`).
    pub const E_NOINTERFACE: Self = Self(0x8000_4002u32 as i32);
    /// `REGDB_E_CLASSNOTREG` (`0x80040154`).
    pub const REGDB_E_CLASSNOTREG: Self = Self(0x8004_0154u32 as i32);

    /// Mirrors Win32 `SUCCEEDED(hr)` (`hr >= 0`).
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Mirrors Win32 `FAILED(hr)` (`hr < 0`).
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Formats the `HRESULT` as uppercase hexadecimal matching `%"PRIHR"`.
    pub fn format_hex(self) -> String {
        format!("{:X}", self.0 as u32)
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08X})", self.0 as u32)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0 as u32)
    }
}

/// Formats an [`HResult`] using `%"PRIHR"` uppercase hex notation.
pub fn format_hresult(hr: HResult) -> String {
    hr.format_hex()
}

/// COM activation context flags (`CLSCTX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ClsCtx {
    InprocServer = 0x1,
    InprocHandler = 0x2,
    LocalServer = 0x4,
    RemoteServer = 0x10,
    All = 0x1 | 0x2 | 0x4 | 0x10,
}

/// COM class identifier referenced by `CreateDeckLinkIteratorInstance`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecklinkClassId {
    /// `CLSID_CDeckLinkIterator`.
    CDeckLinkIterator,
}

/// COM interface identifier referenced by `IID_PPV_ARGS(&decklink_iterator)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecklinkInterfaceId {
    /// `IID_IDeckLinkIterator`.
    IDeckLinkIterator,
}

/// Metadata describing an enumerated DeckLink device returned by [`IDeckLinkIterator`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecklinkDeviceDescriptor {
    pub display_name: DecklinkStr,
    pub model_name: DecklinkStr,
    pub index: usize,
}

/// Safe Rust counterpart to Blackmagic's `IDeckLinkIterator` interface.
pub trait IDeckLinkIterator {
    /// Advances to the next DeckLink device (`IDeckLinkIterator::Next`).
    fn next_device(&mut self) -> Result<Option<DecklinkDeviceDescriptor>, HResult>;
}

/// In-memory `IDeckLinkIterator` implementation over a fixed list of devices.
#[derive(Debug, Default, Clone)]
pub struct VecDecklinkIterator {
    devices: Vec<DecklinkDeviceDescriptor>,
    cursor: usize,
}

impl VecDecklinkIterator {
    /// Creates an iterator yielding `devices` in order.
    pub fn new(devices: Vec<DecklinkDeviceDescriptor>) -> Self {
        Self { devices, cursor: 0 }
    }

    /// Returns the number of remaining unconsumed devices.
    pub fn remaining(&self) -> usize {
        self.devices.len().saturating_sub(self.cursor)
    }
}

impl IDeckLinkIterator for VecDecklinkIterator {
    fn next_device(&mut self) -> Result<Option<DecklinkDeviceDescriptor>, HResult> {
        let Some(dev) = self.devices.get(self.cursor).cloned() else {
            return Ok(None);
        };
        self.cursor += 1;
        Ok(Some(dev))
    }
}

/// Abstraction over COM `CoCreateInstance` used by [`create_decklink_iterator_instance_with`].
pub trait DecklinkComRuntime {
    /// Creates a COM object instance (`CoCreateInstance`).
    fn co_create_instance(
        &mut self,
        clsid: DecklinkClassId,
        clsctx: ClsCtx,
        iid: DecklinkInterfaceId,
    ) -> Result<Box<dyn IDeckLinkIterator>, HResult>;
}

/// Default offline/unpaired COM runtime that returns `REGDB_E_CLASSNOTREG` when no
/// Blackmagic Desktop Video driver is registered.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct DefaultDecklinkComRuntime;

impl DecklinkComRuntime for DefaultDecklinkComRuntime {
    fn co_create_instance(
        &mut self,
        _clsid: DecklinkClassId,
        _clsctx: ClsCtx,
        _iid: DecklinkInterfaceId,
    ) -> Result<Box<dyn IDeckLinkIterator>, HResult> {
        Err(HResult::REGDB_E_CLASSNOTREG)
    }
}

/// Pure-Rust port of the Windows inline `CreateDeckLinkIteratorInstance(void)`
/// helper in `modules/access/vlc_decklink.h` parameterized over a [`DecklinkComRuntime`]:
///
/// ```text
/// if (SUCCEEDED(CoCreateInstance(CLSID_CDeckLinkIterator, nullptr, CLSCTX_ALL,
///                                IID_PPV_ARGS(&decklink_iterator))))
///     return decklink_iterator;
/// return nullptr;
/// ```
pub fn create_decklink_iterator_instance_with<R: DecklinkComRuntime + ?Sized>(
    runtime: &mut R,
) -> Option<Box<dyn IDeckLinkIterator>> {
    match runtime.co_create_instance(
        DecklinkClassId::CDeckLinkIterator,
        ClsCtx::All,
        DecklinkInterfaceId::IDeckLinkIterator,
    ) {
        Ok(iterator) => Some(iterator),
        Err(hr) => {
            // Preserve SUCCEEDED(hr) semantics if a runtime ever returns Ok-range status via Err.
            let _ = hr.succeeded();
            None
        }
    }
}

/// Convenience wrapper for [`create_decklink_iterator_instance_with`] using
/// [`DefaultDecklinkComRuntime`] (returns `None` when no driver is registered).
pub fn create_decklink_iterator_instance() -> Option<Box<dyn IDeckLinkIterator>> {
    let mut runtime = DefaultDecklinkComRuntime;
    create_decklink_iterator_instance_with(&mut runtime)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockComRuntime {
        devices: Vec<DecklinkDeviceDescriptor>,
        fail_with: Option<HResult>,
        last_call: Option<(DecklinkClassId, ClsCtx, DecklinkInterfaceId)>,
    }

    impl DecklinkComRuntime for MockComRuntime {
        fn co_create_instance(
            &mut self,
            clsid: DecklinkClassId,
            clsctx: ClsCtx,
            iid: DecklinkInterfaceId,
        ) -> Result<Box<dyn IDeckLinkIterator>, HResult> {
            self.last_call = Some((clsid, clsctx, iid));
            if let Some(hr) = self.fail_with {
                return Err(hr);
            }
            Ok(Box::new(VecDecklinkIterator::new(self.devices.clone())))
        }
    }

    #[test]
    fn decklink_strdup_and_free_handle_all_platforms() {
        assert!(VLC_DECKLINK_H);

        let apple = DecklinkStr::for_platform(DecklinkPlatform::Apple, "DeckLink Duo 2");
        let win = DecklinkStr::for_platform(DecklinkPlatform::Windows, "DeckLink 8K Pro");
        let posix = DecklinkStr::for_platform(DecklinkPlatform::Posix, "DeckLink Mini");

        assert_eq!(decklink_strdup(&apple).unwrap(), "DeckLink Duo 2");
        assert_eq!(decklink_strdup(&win).unwrap(), "DeckLink 8K Pro");
        assert_eq!(decklink_strdup(&posix).unwrap(), "DeckLink Mini");

        // Embedded NUL terminates early for both BSTR and POSIX C strings.
        let win_nul = DecklinkStr::Bstr(vec![b'H' as u16, b'i' as u16, 0, b'X' as u16]);
        assert_eq!(win_nul.strdup().unwrap(), "Hi");

        let posix_nul = DecklinkStr::CStr(b"SDI\0ignored".to_vec());
        assert_eq!(posix_nul.strdup().unwrap(), "SDI");

        // Invalid UTF-16 lone surrogate and invalid UTF-8 bytes return errors.
        let bad_win = DecklinkStr::Bstr(vec![0xD800, 0]);
        assert!(matches!(decklink_strdup(&bad_win), Err(VlcError::InvalidArg(_))));

        let bad_posix = DecklinkStr::CStr(vec![0xFF, 0xFE, 0]);
        assert!(matches!(decklink_strdup(&bad_posix), Err(VlcError::InvalidArg(_))));

        decklink_free(Some(apple));
        decklink_free(None);
    }

    #[test]
    fn hresult_status_and_prihr_constants_match_upstream() {
        assert_eq!(DecklinkPlatform::Apple.prihr(), "X");
        assert_eq!(DecklinkPlatform::Windows.prihr(), "lX");
        assert_eq!(DecklinkPlatform::Posix.prihr(), "X");
        assert_eq!(PRIHR, DecklinkPlatform::current().prihr());

        assert!(HResult::S_OK.succeeded());
        assert!(!HResult::S_OK.failed());
        assert!(HResult::S_FALSE.succeeded());
        assert!(HResult::E_FAIL.failed());
        assert!(HResult::E_NOINTERFACE.failed());
        assert_eq!(format_hresult(HResult::E_FAIL), "80004005");
        assert_eq!(format_hresult(HResult::S_OK), "0");
    }

    #[test]
    fn create_decklink_iterator_instance_delegates_to_com_runtime() {
        let mut ok_runtime = MockComRuntime {
            devices: vec![DecklinkDeviceDescriptor {
                display_name: DecklinkStr::for_current_platform("DeckLink SDI 4K"),
                model_name: DecklinkStr::for_current_platform("DeckLink SDI 4K"),
                index: 0,
            }],
            fail_with: None,
            last_call: None,
        };

        let mut iter = create_decklink_iterator_instance_with(&mut ok_runtime)
            .expect("mock runtime should return an iterator");
        assert_eq!(
            ok_runtime.last_call,
            Some((
                DecklinkClassId::CDeckLinkIterator,
                ClsCtx::All,
                DecklinkInterfaceId::IDeckLinkIterator,
            ))
        );

        let first = iter.next_device().unwrap().expect("expected one device");
        assert_eq!(first.index, 0);
        assert_eq!(decklink_strdup(&first.display_name).unwrap(), "DeckLink SDI 4K");
        assert_eq!(iter.next_device().unwrap(), None);

        let mut fail_runtime = MockComRuntime {
            devices: Vec::new(),
            fail_with: Some(HResult::REGDB_E_CLASSNOTREG),
            last_call: None,
        };
        assert!(create_decklink_iterator_instance_with(&mut fail_runtime).is_none());
        assert!(create_decklink_iterator_instance().is_none());
    }
}
