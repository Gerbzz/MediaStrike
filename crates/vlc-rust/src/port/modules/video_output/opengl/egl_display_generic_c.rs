//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/egl_display_generic.c`.
//!
//! Copyright (C) 2021 Videolabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// EGL enum integer type (`EGLenum`).
pub type EglEnum = u32;

/// EGL attribute integer type (`EGLAttrib`).
pub type EglAttrib = isize;

/// Opaque handle representing an `EGLDisplay`.
pub type EglDisplayHandle = usize;

/// Opaque handle representing an `EGLNativeDisplayType`.
pub type EglNativeDisplay = usize;

/// Sentinel representing `EGL_NO_DISPLAY`.
pub const EGL_NO_DISPLAY: EglDisplayHandle = 0;

/// Sentinel representing `EGL_DEFAULT_DISPLAY`.
pub const EGL_DEFAULT_DISPLAY: EglNativeDisplay = 0;

/// `EGL_TRUE` boolean attribute value.
pub const EGL_TRUE: EglAttrib = 1;

/// `EGL_NONE` attribute list terminator.
pub const EGL_NONE: EglAttrib = 0x3038;

/// `EGL_EXTENSIONS` query key for `eglQueryString`.
pub const EGL_EXTENSIONS: EglEnum = 0x3055;

/// `EGL_PLATFORM_X11_KHR` (`EGL_KHR_platform_x11`).
pub const EGL_PLATFORM_X11_KHR: EglEnum = 0x31D5;

/// `EGL_PLATFORM_WAYLAND_KHR` (`EGL_KHR_platform_wayland`).
pub const EGL_PLATFORM_WAYLAND_KHR: EglEnum = 0x31D8;

/// `EGL_TRACK_REFERENCES_KHR` (`EGL_KHR_display_reference`).
pub const EGL_TRACK_REFERENCES_KHR: EglAttrib = 0x3352;

/// Extension token for `EGL_EXT_platform_x11`.
pub const EXT_PLATFORM_X11: &str = "EGL_EXT_platform_x11";

/// Extension token for `EGL_EXT_platform_wayland`.
pub const EXT_PLATFORM_WAYLAND: &str = "EGL_EXT_platform_wayland";

/// Extension token for `EGL_KHR_display_reference`.
pub const KHR_DISPLAY_REFERENCE: &str = "EGL_KHR_display_reference";

/// Default attribute list passed to `eglGetPlatformDisplay` when
/// `EGL_KHR_display_reference` is supported.
pub const DISPLAY_REFERENCE_ATTRIBS: [EglAttrib; 3] =
    [EGL_TRACK_REFERENCES_KHR, EGL_TRUE, EGL_NONE];

/// Module metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_DESCRIPTION: &str = "EGL generic display";
pub const MODULE_CAPABILITY: &str = "egl display";
pub const MODULE_SCORE: i32 = 1;
pub const MODULE_SHORTCUT: &str = "egl_display_generic";

/// Pure-Rust representation of `struct vlc_egl_display` (`egl_display.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEglDisplay {
    pub display: EglDisplayHandle,
    pub platform: Option<EglEnum>,
}

impl Default for VlcEglDisplay {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcEglDisplay {
    /// Creates an uninitialized `VlcEglDisplay` with `EGL_NO_DISPLAY`.
    pub const fn new() -> Self {
        Self {
            display: EGL_NO_DISPLAY,
            platform: None,
        }
    }
}

/// Platform selection policy mirroring `#if defined(__ANDROID__) || defined(__EMSCRIPTEN__)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EglDisplayTarget {
    /// Android / Emscripten: `eglGetDisplay(EGL_DEFAULT_DISPLAY)` is refcounted.
    RefcountedDefault,
    /// Desktop platforms: requires `EGL_KHR_display_reference` and `eglGetPlatformDisplay`.
    PlatformDisplayReference,
}

impl EglDisplayTarget {
    /// Returns the compile-time target policy for the current build target.
    pub const fn current() -> Self {
        if cfg!(any(target_os = "android", target_os = "emscripten")) {
            Self::RefcountedDefault
        } else {
            Self::PlatformDisplayReference
        }
    }
}

/// Safe trait abstracting the EGL display-discovery calls used by `egl_display_generic.c`.
pub trait EglDisplayProvider {
    /// Mirrors `eglQueryString(display, name)`.
    fn query_string(&self, display: EglDisplayHandle, name: EglEnum) -> Option<&str>;

    /// Mirrors `eglGetDisplay(native_display)`.
    fn get_display(&self, native_display: EglNativeDisplay) -> EglDisplayHandle;

    /// Mirrors `eglGetPlatformDisplay(platform, native_display, attribs)`.
    fn get_platform_display(
        &self,
        platform: EglEnum,
        native_display: EglNativeDisplay,
        attribs: &[EglAttrib],
    ) -> EglDisplayHandle;
}

/// Pure-Rust implementation of `vlc_gl_StrHasToken(apis, api)` from `vlc_opengl.h`.
///
/// Checks whether `extensions` contains `token` as an exact space-delimited token.
pub fn vlc_gl_str_has_token(extensions: Option<&str>, token: &str) -> bool {
    let Some(exts) = extensions else {
        return false;
    };
    if token.is_empty() || token.contains(' ') {
        return false;
    }
    exts.split(' ').any(|candidate| candidate == token)
}

/// Mirrors `GetPlatform(const char *extensions)`.
///
/// Returns `EGL_PLATFORM_X11_KHR` if `EGL_EXT_platform_x11` is advertised,
/// otherwise `EGL_PLATFORM_WAYLAND_KHR` if `EGL_EXT_platform_wayland` is advertised,
/// or `0` when neither platform extension is present.
pub fn get_platform(extensions: Option<&str>) -> EglEnum {
    if vlc_gl_str_has_token(extensions, EXT_PLATFORM_X11) {
        return EGL_PLATFORM_X11_KHR;
    }
    if vlc_gl_str_has_token(extensions, EXT_PLATFORM_WAYLAND) {
        return EGL_PLATFORM_WAYLAND_KHR;
    }
    0
}

/// Mirrors `Open(struct vlc_egl_display *display)` for the current build target.
pub fn open(display: &mut VlcEglDisplay, provider: &dyn EglDisplayProvider) -> VlcResult<()> {
    open_for_target(display, provider, EglDisplayTarget::current())
}

/// Opens a generic EGL display using an explicit [`EglDisplayTarget`] policy.
pub fn open_for_target(
    display: &mut VlcEglDisplay,
    provider: &dyn EglDisplayProvider,
    target: EglDisplayTarget,
) -> VlcResult<()> {
    match target {
        EglDisplayTarget::RefcountedDefault => {
            display.platform = None;
            display.display = provider.get_display(EGL_DEFAULT_DISPLAY);
        }
        EglDisplayTarget::PlatformDisplayReference => {
            let extensions = provider.query_string(EGL_NO_DISPLAY, EGL_EXTENSIONS);
            if !vlc_gl_str_has_token(extensions, KHR_DISPLAY_REFERENCE) {
                return Err(VlcError::Generic(
                    "EGL_KHR_display_reference extension not available".into(),
                ));
            }

            let platform = get_platform(extensions);
            if platform == 0 {
                return Err(VlcError::Generic(
                    "no supported EGL platform extension (X11 or Wayland) found".into(),
                ));
            }

            display.platform = Some(platform);
            display.display = provider.get_platform_display(
                platform,
                EGL_DEFAULT_DISPLAY,
                &DISPLAY_REFERENCE_ATTRIBS,
            );
        }
    }

    if display.display == EGL_NO_DISPLAY {
        return Err(VlcError::Generic(
            "eglGetDisplay / eglGetPlatformDisplay returned EGL_NO_DISPLAY".into(),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockEglProvider {
        extensions: Option<String>,
        default_display: EglDisplayHandle,
        platform_display: EglDisplayHandle,
        last_platform_call: RefCell<Option<(EglEnum, EglNativeDisplay, Vec<EglAttrib>)>>,
    }

    impl MockEglProvider {
        fn new(extensions: Option<&str>, platform_display: EglDisplayHandle) -> Self {
            Self {
                extensions: extensions.map(str::to_owned),
                default_display: EGL_NO_DISPLAY,
                platform_display,
                last_platform_call: RefCell::new(None),
            }
        }
    }

    impl EglDisplayProvider for MockEglProvider {
        fn query_string(&self, display: EglDisplayHandle, name: EglEnum) -> Option<&str> {
            if display == EGL_NO_DISPLAY && name == EGL_EXTENSIONS {
                self.extensions.as_deref()
            } else {
                None
            }
        }

        fn get_display(&self, _native_display: EglNativeDisplay) -> EglDisplayHandle {
            self.default_display
        }

        fn get_platform_display(
            &self,
            platform: EglEnum,
            native_display: EglNativeDisplay,
            attribs: &[EglAttrib],
        ) -> EglDisplayHandle {
            *self.last_platform_call.borrow_mut() =
                Some((platform, native_display, attribs.to_vec()));
            self.platform_display
        }
    }

    #[test]
    fn token_matching_is_exact_and_whitespace_delimited() {
        let exts = Some("  EGL_KHR_display_reference   EGL_EXT_platform_x11_fake EGL_EXT_platform_wayland ");
        assert!(vlc_gl_str_has_token(exts, KHR_DISPLAY_REFERENCE));
        assert!(vlc_gl_str_has_token(exts, EXT_PLATFORM_WAYLAND));
        assert!(!vlc_gl_str_has_token(exts, EXT_PLATFORM_X11));
        assert!(!vlc_gl_str_has_token(None, KHR_DISPLAY_REFERENCE));
        assert!(!vlc_gl_str_has_token(exts, ""));
    }

    #[test]
    fn get_platform_prefers_x11_then_wayland() {
        assert_eq!(
            get_platform(Some("EGL_EXT_platform_wayland EGL_EXT_platform_x11")),
            EGL_PLATFORM_X11_KHR
        );
        assert_eq!(
            get_platform(Some("EGL_EXT_platform_wayland")),
            EGL_PLATFORM_WAYLAND_KHR
        );
        assert_eq!(get_platform(Some("EGL_KHR_display_reference")), 0);
        assert_eq!(get_platform(None), 0);
    }

    #[test]
    fn open_platform_display_reference_passes_track_references_attribs() {
        let provider = MockEglProvider::new(
            Some("EGL_KHR_display_reference EGL_EXT_platform_wayland"),
            0xDEAD_BEEF,
        );
        let mut display = VlcEglDisplay::new();

        open_for_target(&mut display, &provider, EglDisplayTarget::PlatformDisplayReference)
            .expect("expected valid EGL display handle");

        assert_eq!(display.display, 0xDEAD_BEEF);
        assert_eq!(display.platform, Some(EGL_PLATFORM_WAYLAND_KHR));
        let recorded = provider.last_platform_call.borrow().clone().unwrap();
        assert_eq!(
            recorded,
            (
                EGL_PLATFORM_WAYLAND_KHR,
                EGL_DEFAULT_DISPLAY,
                vec![EGL_TRACK_REFERENCES_KHR, EGL_TRUE, EGL_NONE]
            )
        );
    }

    #[test]
    fn open_rejects_missing_extensions_or_no_display() {
        let missing_ref = MockEglProvider::new(Some("EGL_EXT_platform_x11"), 0x1234);
        let mut d1 = VlcEglDisplay::new();
        assert!(matches!(
            open_for_target(&mut d1, &missing_ref, EglDisplayTarget::PlatformDisplayReference),
            Err(VlcError::Generic(_))
        ));

        let missing_plat = MockEglProvider::new(Some("EGL_KHR_display_reference"), 0x1234);
        let mut d2 = VlcEglDisplay::new();
        assert!(matches!(
            open_for_target(&mut d2, &missing_plat, EglDisplayTarget::PlatformDisplayReference),
            Err(VlcError::Generic(_))
        ));

        let no_disp = MockEglProvider::new(
            Some("EGL_KHR_display_reference EGL_EXT_platform_x11"),
            EGL_NO_DISPLAY,
        );
        let mut d3 = VlcEglDisplay::new();
        assert!(matches!(
            open_for_target(&mut d3, &no_disp, EglDisplayTarget::PlatformDisplayReference),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn open_refcounted_default_uses_egl_get_display() {
        let mut provider = MockEglProvider::new(None, EGL_NO_DISPLAY);
        provider.default_display = 0xCAFE_BABE;
        let mut display = VlcEglDisplay::new();

        open_for_target(&mut display, &provider, EglDisplayTarget::RefcountedDefault)
            .expect("refcounted default display should succeed");
        assert_eq!(display.display, 0xCAFE_BABE);
        assert_eq!(display.platform, None);
    }
}
