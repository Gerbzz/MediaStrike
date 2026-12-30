//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/qt/maininterface/win32windoweffects_module.cpp`
//! (with companion interface declarations from `win32windoweffects_module.hpp`
//! and `windoweffects_module.hpp`).
//!
//! Upstream provenance: Copyright (C) 2024 VLC authors and VideoLAN,
//! licensed under GPL-2.0-or-later (VLC module tree: LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Implements Windows 11 22H2 (build 22621+) DWM system backdrop ("blur behind")
//! window-effect availability checks and attribute application in safe pure Rust.

use crate::prelude::*;

/// Extended window style bit `WS_EX_NOREDIRECTIONBITMAP` (`0x00200000L`).
pub const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;

/// DWM window attribute `DWMWA_SYSTEMBACKDROP_TYPE` (`38`).
pub const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;

/// Minimum Windows major version required for native acrylic backdrop (`10`).
pub const WIN11_22H2_MAJOR: u32 = 10;

/// Minimum Windows minor version required for native acrylic backdrop (`0`).
pub const WIN11_22H2_MINOR: u32 = 0;

/// Minimum Windows build number required for Windows 11 22H2 backdrop (`22621`).
pub const WIN11_22H2_BUILD: u32 = 22_621;

/// Diagnostic message emitted when a non-frameless window lacks `WS_EX_NOREDIRECTIONBITMAP`.
pub const INELIGIBLE_BACKDROP_DIAGNOSTIC: &str =
    "Target window is not frameless and does not use WS_EX_NOREDIRECTIONBITMAP, \
     window can not be translucent for the Windows 11 22H2 native acrylic backdrop effect.";

/// Window effect kinds corresponding to `WindowEffectsModule::Effect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowEffect {
    BlurBehind,
}

/// Windows DWM system backdrop values corresponding to `enum BackdropType`
/// in `win32windoweffects_module.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum BackdropType {
    /// `DWMSBT_NONE = 1`
    None = 1,
    /// `DWMSBT_TRANSIENTWINDOW = 3`
    TransientWindow = 3,
}

impl BackdropType {
    /// Maps a boolean enable flag to the corresponding DWM backdrop value.
    pub const fn from_enable(enable: bool) -> Self {
        if enable {
            Self::TransientWindow
        } else {
            Self::None
        }
    }

    /// Returns the raw `u32` DWM attribute value.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

/// Operating system family corresponding to `QOperatingSystemVersion::OSType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum OsPlatform {
    Windows,
    MacOs,
    Linux,
    Other,
}

/// Operating system version descriptor corresponding to `QOperatingSystemVersion`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct OsVersion {
    pub platform: OsPlatform,
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
}

impl OsVersion {
    /// Creates an OS version descriptor.
    pub const fn new(platform: OsPlatform, major: u32, minor: u32, micro: u32) -> Self {
        Self {
            platform,
            major,
            minor,
            micro,
        }
    }

    /// Convenience constructor for a Windows version tuple `(major, minor, build)`.
    pub const fn windows(major: u32, minor: u32, build: u32) -> Self {
        Self::new(OsPlatform::Windows, major, minor, build)
    }

    /// Minimum Windows 11 22H2 version (`Windows 10.0.22621`).
    pub const fn win11_22h2_min() -> Self {
        Self::windows(WIN11_22H2_MAJOR, WIN11_22H2_MINOR, WIN11_22H2_BUILD)
    }

    /// Returns `true` if this version is Windows 10.0.22621 or newer.
    pub const fn supports_win32_backdrop(self) -> bool {
        if !matches!(self.platform, OsPlatform::Windows) {
            return false;
        }
        if self.major != WIN11_22H2_MAJOR {
            return self.major > WIN11_22H2_MAJOR;
        }
        if self.minor != WIN11_22H2_MINOR {
            return self.minor > WIN11_22H2_MINOR;
        }
        self.micro >= WIN11_22H2_BUILD
    }
}

/// 2D integer rectangle for optional region descriptors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Window clip/effect region corresponding to `QRegion`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Region {
    pub rects: Vec<Rect>,
}

/// Subset of Qt window flags inspected by the Win32 effects backend.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WindowFlags {
    pub frameless_window_hint: bool,
}

impl WindowFlags {
    /// Returns `true` when `Qt::FramelessWindowHint` is set.
    pub const fn is_frameless(self) -> bool {
        self.frameless_window_hint
    }
}

/// Recorded `DwmSetWindowAttribute` invocation for deterministic inspection/testing.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DwmAttributeCall {
    pub hwnd: usize,
    pub attribute: u32,
    pub value: u32,
}

/// Safe abstraction over a native Win32/Qt window (`QWindow` + `HWND`).
pub trait Win32Window {
    /// Returns the native window handle (`QWindow::winId()`), or `0` if unrealized.
    fn win_id(&self) -> usize;

    /// Returns the Qt window flags (`QWindow::flags()`).
    fn flags(&self) -> WindowFlags;

    /// Returns the Win32 extended window style (`GetWindowLong(hwnd, GWL_EXSTYLE)`).
    fn extended_style(&self) -> u32;

    /// Applies a DWM window attribute (`DwmSetWindowAttribute`).
    fn dwm_set_window_attribute(&mut self, attribute: u32, value: u32) -> VlcResult<()>;
}

/// In-memory safe window model implementing [`Win32Window`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Win32WindowState {
    pub win_id: usize,
    pub flags: WindowFlags,
    pub ex_style: u32,
    pub dwm_calls: Vec<DwmAttributeCall>,
    pub current_backdrop: Option<BackdropType>,
}

impl Win32WindowState {
    /// Creates a new window state with the given native handle, flags, and `GWL_EXSTYLE`.
    pub fn new(win_id: usize, flags: WindowFlags, ex_style: u32) -> Self {
        Self {
            win_id,
            flags,
            ex_style,
            dwm_calls: Vec::new(),
            current_backdrop: None,
        }
    }
}

impl Win32Window for Win32WindowState {
    fn win_id(&self) -> usize {
        self.win_id
    }

    fn flags(&self) -> WindowFlags {
        self.flags
    }

    fn extended_style(&self) -> u32 {
        self.ex_style
    }

    fn dwm_set_window_attribute(&mut self, attribute: u32, value: u32) -> VlcResult<()> {
        self.dwm_calls.push(DwmAttributeCall {
            hwnd: self.win_id,
            attribute,
            value,
        });
        if attribute == DWMWA_SYSTEMBACKDROP_TYPE {
            self.current_backdrop = match value {
                1 => Some(BackdropType::None),
                3 => Some(BackdropType::TransientWindow),
                _ => None,
            };
        }
        Ok(())
    }
}

/// Evaluates effect availability and returns an optional diagnostic message if rejected.
pub fn evaluate_effect_availability<W: Win32Window + ?Sized>(
    window: &W,
    effect: WindowEffect,
) -> (bool, Option<&'static str>) {
    match effect {
        WindowEffect::BlurBehind => {
            if !window.flags().is_frameless() {
                let extended_style = window.extended_style();
                if (extended_style & WS_EX_NOREDIRECTIONBITMAP) == 0 {
                    return (false, Some(INELIGIBLE_BACKDROP_DIAGNOSTIC));
                }
            }
            (true, None)
        }
    }
}

/// Pure-Rust port of static `isEffectAvailable(const QWindow*, WindowEffectsModule::Effect)`.
pub fn is_effect_available<W: Win32Window + ?Sized>(window: &W, effect: WindowEffect) -> bool {
    evaluate_effect_availability(window, effect).0
}

/// Pure-Rust port of static `setBlurBehind(QWindow*, bool enable, const QRegion& region)`.
///
/// Mirrors the upstream preconditions (`window` and `window->winId()` must be valid)
/// and sets `DWMWA_SYSTEMBACKDROP_TYPE` (`38`) to `DWMSBT_TRANSIENTWINDOW` (`3`) when
/// `enable` is `true`, or `DWMSBT_NONE` (`1`) when `enable` is `false`.
pub fn set_blur_behind<W: Win32Window + ?Sized>(
    window: &mut W,
    enable: bool,
    region: Option<&Region>,
) -> VlcResult<()> {
    let _ = region;

    if window.win_id() == 0 {
        return Err(VlcError::InvalidArg(
            "window has null win_id; QWindow::create() must precede set_blur_behind".to_owned(),
        ));
    }

    let backdrop_type = BackdropType::from_enable(enable);
    window.dwm_set_window_attribute(DWMWA_SYSTEMBACKDROP_TYPE, backdrop_type.as_raw())
}

/// Opened Win32 window-effects module instance corresponding to `WindowEffectsModule`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32WindowEffectsModule {
    pub os_version: OsVersion,
}

impl Win32WindowEffectsModule {
    /// Checks whether `effect` is supported on `window`.
    pub fn is_effect_available<W: Win32Window + ?Sized>(
        &self,
        window: &W,
        effect: WindowEffect,
    ) -> bool {
        is_effect_available(window, effect)
    }

    /// Enables or disables the Win32 DWM blur-behind backdrop on `window`.
    pub fn set_blur_behind<W: Win32Window + ?Sized>(
        &self,
        window: &mut W,
        enable: bool,
        region: Option<&Region>,
    ) -> VlcResult<()> {
        set_blur_behind(window, enable, region)
    }
}

/// Pure-Rust port of `QtWin32WindowEffectsOpen(vlc_object_t* p_this)`.
///
/// Succeeds (`VLC_SUCCESS`) only on Windows 11 22H2 (build 22621) or newer;
/// returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) otherwise.
pub fn qt_win32_window_effects_open(os_version: OsVersion) -> VlcResult<Win32WindowEffectsModule> {
    if !os_version.supports_win32_backdrop() {
        return Err(VlcError::Generic(
            "Windows 10.0.22621 (Windows 11 22H2) or newer is required".to_owned(),
        ));
    }

    Ok(Win32WindowEffectsModule { os_version })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_requires_windows_11_22h2_or_newer() {
        assert!(qt_win32_window_effects_open(OsVersion::windows(10, 0, 22620)).is_err());
        assert!(qt_win32_window_effects_open(OsVersion::new(OsPlatform::Linux, 11, 0, 30000)).is_err());

        let module = qt_win32_window_effects_open(OsVersion::win11_22h2_min())
            .expect("Windows 11 22H2 build 22621 should open");
        assert_eq!(module.os_version, OsVersion::windows(10, 0, 22621));

        assert!(qt_win32_window_effects_open(OsVersion::windows(10, 0, 26100)).is_ok());
        assert!(qt_win32_window_effects_open(OsVersion::windows(11, 0, 0)).is_ok());
    }

    #[test]
    fn effect_availability_checks_frameless_or_noredirectionbitmap() {
        let frameless = Win32WindowState::new(
            0x1234,
            WindowFlags {
                frameless_window_hint: true,
            },
            0,
        );
        assert!(is_effect_available(&frameless, WindowEffect::BlurBehind));

        let framed_with_noredir = Win32WindowState::new(
            0x1234,
            WindowFlags {
                frameless_window_hint: false,
            },
            WS_EX_NOREDIRECTIONBITMAP,
        );
        assert_eq!(
            evaluate_effect_availability(&framed_with_noredir, WindowEffect::BlurBehind),
            (true, None)
        );

        let framed_without_noredir = Win32WindowState::new(
            0x1234,
            WindowFlags {
                frameless_window_hint: false,
            },
            0,
        );
        assert_eq!(
            evaluate_effect_availability(&framed_without_noredir, WindowEffect::BlurBehind),
            (false, Some(INELIGIBLE_BACKDROP_DIAGNOSTIC))
        );
    }

    #[test]
    fn set_blur_behind_toggles_dwm_systembackdrop_attribute() {
        let module = qt_win32_window_effects_open(OsVersion::windows(10, 0, 22631)).unwrap();
        let mut window = Win32WindowState::new(
            0xCAFE,
            WindowFlags {
                frameless_window_hint: true,
            },
            0,
        );
        let region = Region {
            rects: vec![Rect {
                x: 0,
                y: 0,
                width: 640,
                height: 480,
            }],
        };

        module
            .set_blur_behind(&mut window, true, Some(&region))
            .expect("enable blur behind");
        assert_eq!(window.current_backdrop, Some(BackdropType::TransientWindow));
        assert_eq!(
            window.dwm_calls[0],
            DwmAttributeCall {
                hwnd: 0xCAFE,
                attribute: DWMWA_SYSTEMBACKDROP_TYPE,
                value: BackdropType::TransientWindow.as_raw(),
            }
        );

        module
            .set_blur_behind(&mut window, false, None)
            .expect("disable blur behind");
        assert_eq!(window.current_backdrop, Some(BackdropType::None));
        assert_eq!(
            window.dwm_calls[1],
            DwmAttributeCall {
                hwnd: 0xCAFE,
                attribute: DWMWA_SYSTEMBACKDROP_TYPE,
                value: BackdropType::None.as_raw(),
            }
        );
    }

    #[test]
    fn set_blur_behind_rejects_unrealized_window() {
        let mut unrealized = Win32WindowState::new(0, WindowFlags::default(), 0);
        let err = set_blur_behind(&mut unrealized, true, None).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(unrealized.dwm_calls.is_empty());
    }
}
