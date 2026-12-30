//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/win32windoweffects_module.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/win32windoweffects_module.hpp` (~25 LOC)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (preserving upstream VLC licensing)
//!
//! Declares the Win32 DWM window-effects module entry point
//! (`QtWin32WindowEffectsOpen(vlc_object_t* p_this)`) along with safe pure-Rust
//! representations of the `vlc_object_t` host object and `WindowEffectsModule`
//! callback table bound during module initialization.

use crate::prelude::*;

/// Upstream C/C++ header guard identifier (`WIN32WINDOWEFFECTS_MODULE_HPP`).
pub const WIN32_WINDOW_EFFECTS_MODULE_HEADER_GUARD: &str = "WIN32WINDOWEFFECTS_MODULE_HPP";

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Win32 Desktop Window Manager attribute `DWMWA_SYSTEMBACKDROP_TYPE` (`38`).
pub const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;

/// Win32 extended window style `WS_EX_NOREDIRECTIONBITMAP` (`0x00200000L`).
pub const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;

/// Windows OS version tuple used to verify Windows 11 22H2+ backdrop support.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct OsVersion {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

impl OsVersion {
    /// Creates an [`OsVersion`] from `(major, minor, build)`.
    pub const fn new(major: u32, minor: u32, build: u32) -> Self {
        Self { major, minor, build }
    }

    /// Returns `true` when this version meets or exceeds Windows 11 22H2 (`10.0.22621`).
    pub const fn supports_win32_system_backdrop(self) -> bool {
        if self.major > WINDOWS_11_22H2_MIN_VERSION.major {
            return true;
        }
        if self.major < WINDOWS_11_22H2_MIN_VERSION.major {
            return false;
        }
        if self.minor > WINDOWS_11_22H2_MIN_VERSION.minor {
            return true;
        }
        if self.minor < WINDOWS_11_22H2_MIN_VERSION.minor {
            return false;
        }
        self.build >= WINDOWS_11_22H2_MIN_VERSION.build
    }
}

impl Default for OsVersion {
    fn default() -> Self {
        WINDOWS_11_22H2_MIN_VERSION
    }
}

/// Minimum Windows version required by `QtWin32WindowEffectsOpen` (`10.0.22621`).
pub const WINDOWS_11_22H2_MIN_VERSION: OsVersion = OsVersion::new(10, 0, 22621);

/// Supported effects exposed by `WindowEffectsModule::Effect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum WindowEffect {
    BlurBehind,
}

/// Win32 DWM system backdrop types (`DWM_SYSTEMBACKDROP_TYPE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum BackdropType {
    /// `DWMSBT_NONE = 1`: disables DWM system backdrop.
    #[default]
    None = 1,
    /// `DWMSBT_TRANSIENTWINDOW = 3`: Windows 11 22H2 acrylic transient backdrop.
    TransientWindow = 3,
}

/// Rectangular logical-pixel region element for [`WindowRegion`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowRegionRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl WindowRegionRect {
    /// Constructs a new region rectangle.
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }
}

/// Pure-Rust representation of `QRegion` passed to `setBlurBehind`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WindowRegion {
    pub rects: Vec<WindowRegionRect>,
}

impl WindowRegion {
    /// Constructs an empty region (`{}`).
    pub const fn empty() -> Self {
        Self { rects: Vec::new() }
    }
}

/// Pure-Rust representation of a target Win32 `QWindow`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Win32Window {
    pub hwnd: u64,
    pub frameless: bool,
    pub ex_style: u32,
    pub backdrop: BackdropType,
    pub last_dwm_attribute: Option<u32>,
}

impl Win32Window {
    /// Creates a new window descriptor with a valid Win32 handle (`HWND`).
    pub const fn new(hwnd: u64, frameless: bool, ex_style: u32) -> Self {
        Self {
            hwnd,
            frameless,
            ex_style,
            backdrop: BackdropType::None,
            last_dwm_attribute: None,
        }
    }
}

/// Callback table bound onto `WindowEffectsModule` by `QtWin32WindowEffectsOpen`.
#[derive(Debug, Copy, Clone)]
pub struct Win32WindowEffectsCallbacks {
    pub is_effect_available: fn(&Win32Window, WindowEffect) -> bool,
    pub set_blur_behind: fn(&mut Win32Window, bool, &WindowRegion) -> VlcResult<()>,
}

/// Pure-Rust counterpart of `vlc_object_t` passed to `QtWin32WindowEffectsOpen`.
#[derive(Debug, Clone)]
pub struct VlcObject {
    pub id: u64,
    pub type_name: String,
    pub meta: VlcMeta,
    pub os_version: OsVersion,
    pub callbacks: Option<Win32WindowEffectsCallbacks>,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            id: 1,
            type_name: String::from("qtwindoweffects"),
            meta: VlcMeta::new(),
            os_version: WINDOWS_11_22H2_MIN_VERSION,
            callbacks: None,
        }
    }
}

impl VlcObject {
    /// Creates a new `VlcObject` with the given object id and host Windows version.
    pub fn new(id: u64, os_version: OsVersion) -> Self {
        Self {
            id,
            type_name: String::from("qtwindoweffects"),
            meta: VlcMeta::new(),
            os_version,
            callbacks: None,
        }
    }
}

/// Checks whether `effect` is available on `window` under Win32 DWM constraints.
///
/// Mirrors `isEffectAvailable`: `BlurBehind` requires either a frameless window
/// (`Qt::FramelessWindowHint`) or `WS_EX_NOREDIRECTIONBITMAP` (`0x00200000`).
pub fn win32_is_effect_available(window: &Win32Window, effect: WindowEffect) -> bool {
    match effect {
        WindowEffect::BlurBehind => {
            window.frameless || (window.ex_style & WS_EX_NOREDIRECTIONBITMAP) != 0
        }
    }
}

/// Applies or clears the Win32 DWM acrylic backdrop effect (`DWMWA_SYSTEMBACKDROP_TYPE`).
///
/// Mirrors `setBlurBehind(QWindow* const window, bool enable, const QRegion& region)`.
pub fn win32_set_blur_behind(
    window: &mut Win32Window,
    enable: bool,
    _region: &WindowRegion,
) -> VlcResult<()> {
    if window.hwnd == 0 {
        return Err(VlcError::InvalidArg(
            "window HWND must be created (non-zero) before calling setBlurBehind".into(),
        ));
    }

    window.backdrop = if enable {
        BackdropType::TransientWindow
    } else {
        BackdropType::None
    };
    window.last_dwm_attribute = Some(DWMWA_SYSTEMBACKDROP_TYPE);
    Ok(())
}

/// Pure-Rust entry point for `int QtWin32WindowEffectsOpen(vlc_object_t* p_this);`.
///
/// Validates `p_this`, verifies Windows 11 22H2+ (`10.0.22621`) availability,
/// and binds the Win32 window-effects callbacks onto the object.
pub fn qt_win32_window_effects_open(p_this: Option<&mut VlcObject>) -> VlcResult<()> {
    let obj = p_this.ok_or(VlcError::NoObj)?;
    if obj.id == 0 {
        return Err(VlcError::NoObj);
    }

    if !obj.os_version.supports_win32_system_backdrop() {
        return Err(VlcError::Generic(format!(
            "Windows version {}.{}.{} is older than required 10.0.22621 for DWM backdrop",
            obj.os_version.major, obj.os_version.minor, obj.os_version.build
        )));
    }

    obj.callbacks = Some(Win32WindowEffectsCallbacks {
        is_effect_available: win32_is_effect_available,
        set_blur_behind: win32_set_blur_behind,
    });

    Ok(())
}

/// C-compatible status-code wrapper for `int QtWin32WindowEffectsOpen(vlc_object_t* p_this);`.
///
/// Returns [`VLC_SUCCESS`] (`0`) on success or [`VLC_EGENERIC`] (`-1`) on failure.
pub fn qt_win32_window_effects_open_code(p_this: Option<&mut VlcObject>) -> i32 {
    match qt_win32_window_effects_open(p_this) {
        Ok(()) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_constants_and_version_checks() {
        assert_eq!(
            WIN32_WINDOW_EFFECTS_MODULE_HEADER_GUARD,
            "WIN32WINDOWEFFECTS_MODULE_HPP"
        );
        assert_eq!(DWMWA_SYSTEMBACKDROP_TYPE, 38);
        assert_eq!(WS_EX_NOREDIRECTIONBITMAP, 0x0020_0000);
        assert!(OsVersion::new(10, 0, 22621).supports_win32_system_backdrop());
        assert!(OsVersion::new(10, 0, 26100).supports_win32_system_backdrop());
        assert!(OsVersion::new(11, 0, 0).supports_win32_system_backdrop());
        assert!(!OsVersion::new(10, 0, 19045).supports_win32_system_backdrop());
        assert!(!OsVersion::new(6, 3, 9600).supports_win32_system_backdrop());
    }

    #[test]
    fn open_rejects_missing_object_or_unsupported_windows_build() {
        assert_eq!(
            qt_win32_window_effects_open(None).unwrap_err(),
            VlcError::NoObj
        );
        assert_eq!(qt_win32_window_effects_open_code(None), VLC_EGENERIC);

        let mut zero_id = VlcObject::new(0, WINDOWS_11_22H2_MIN_VERSION);
        assert_eq!(
            qt_win32_window_effects_open(Some(&mut zero_id)).unwrap_err(),
            VlcError::NoObj
        );

        let mut win10 = VlcObject::new(1, OsVersion::new(10, 0, 19045));
        assert!(matches!(
            qt_win32_window_effects_open(Some(&mut win10)),
            Err(VlcError::Generic(_))
        ));
        assert!(win10.callbacks.is_none());
        assert_eq!(
            qt_win32_window_effects_open_code(Some(&mut win10)),
            VLC_EGENERIC
        );
    }

    #[test]
    fn open_succeeds_on_win11_22h2_and_binds_callbacks() {
        let mut obj = VlcObject::new(42, OsVersion::new(10, 0, 22621));
        assert_eq!(qt_win32_window_effects_open_code(Some(&mut obj)), VLC_SUCCESS);

        let callbacks = obj.callbacks.expect("callbacks must be bound on open");
        let frameless = Win32Window::new(100, true, 0);
        let no_redir = Win32Window::new(101, false, WS_EX_NOREDIRECTIONBITMAP);
        let framed_plain = Win32Window::new(102, false, 0);

        assert!((callbacks.is_effect_available)(
            &frameless,
            WindowEffect::BlurBehind
        ));
        assert!((callbacks.is_effect_available)(
            &no_redir,
            WindowEffect::BlurBehind
        ));
        assert!(!(callbacks.is_effect_available)(
            &framed_plain,
            WindowEffect::BlurBehind
        ));
    }

    #[test]
    fn set_blur_behind_toggles_backdrop_and_validates_hwnd() {
        let region = WindowRegion::empty();

        let mut uncreated = Win32Window::new(0, true, 0);
        assert!(matches!(
            win32_set_blur_behind(&mut uncreated, true, &region),
            Err(VlcError::InvalidArg(_))
        ));

        let mut win = Win32Window::new(0x1234, true, 0);
        win32_set_blur_behind(&mut win, true, &region).unwrap();
        assert_eq!(win.backdrop, BackdropType::TransientWindow);
        assert_eq!(win.last_dwm_attribute, Some(DWMWA_SYSTEMBACKDROP_TYPE));

        win32_set_blur_behind(&mut win, false, &region).unwrap();
        assert_eq!(win.backdrop, BackdropType::None);
        assert_eq!(win.last_dwm_attribute, Some(DWMWA_SYSTEMBACKDROP_TYPE));
    }
}
