//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/egl_display_gbm.c`.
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

#![allow(dead_code)]

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` / `vlc_module_end()`.
pub const MODULE_DESCRIPTION: &str = "EGL GBM display";
pub const MODULE_CAPABILITY: &str = "egl display";
pub const MODULE_SCORE: i32 = 2;
pub const MODULE_SHORTCUT: &str = "egl_display_gbm";

/// Khronos `EGL_PLATFORM_GBM_KHR` platform enum constant (`0x31D7`).
pub const EGL_PLATFORM_GBM_KHR: u32 = 0x31D7;

/// Required EGL client extension token for GBM platform displays.
pub const EGL_KHR_PLATFORM_GBM_EXT: &str = "EGL_KHR_platform_gbm";

/// Sentinel representing `EGL_NO_DISPLAY`.
pub const EGL_NO_DISPLAY: EglDisplayHandle = EglDisplayHandle(0);

/// Default Linux/BSD DRM render and primary device paths probed in order.
pub const DEFAULT_DRM_DEVICE_PATHS: [&str; 4] = [
    "/dev/dri/renderD128",
    "/dev/dri/card0",
    "/dev/dri/renderD129",
    "/dev/dri/card1",
];

/// Opaque handle representing an `EGLDisplay`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EglDisplayHandle(pub u64);

impl EglDisplayHandle {
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Opaque handle representing `struct gbm_device *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GbmDeviceHandle(pub u64);

impl GbmDeviceHandle {
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Module descriptor mirroring VLC's `vlc_module_begin()` declaration.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EglGbmModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

pub const MODULE_DESCRIPTOR: EglGbmModuleDescriptor = EglGbmModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcut: MODULE_SHORTCUT,
};

/// Operations table mirroring `struct vlc_egl_display_ops`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcEglDisplayOps {
    pub name: &'static str,
}

pub const EGL_GBM_DISPLAY_OPS: VlcEglDisplayOps = VlcEglDisplayOps {
    name: "egl_display_gbm",
};

/// Private state mirroring `struct sys` in `egl_display_gbm.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GbmDisplaySys {
    pub device: GbmDeviceHandle,
    pub fd: i32,
    pub device_path: String,
}

/// Display instance mirroring `struct vlc_egl_display`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcEglDisplay {
    pub display: EglDisplayHandle,
    pub ops: Option<VlcEglDisplayOps>,
    pub sys: Option<GbmDisplaySys>,
    pub info_logs: Vec<String>,
}

impl VlcEglDisplay {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.display != EGL_NO_DISPLAY && self.sys.is_some() && self.ops.is_some()
    }
}

/// Platform abstraction for DRM/GBM/EGL calls used by `egl_display_gbm.c`.
pub trait EglGbmBackend {
    /// Mirrors `eglQueryString(EGL_NO_DISPLAY, EGL_EXTENSIONS)`.
    fn query_client_extensions(&self) -> Option<&str>;

    /// Mirrors `vlc_open(path, O_RDWR)`.
    fn open_drm_device(&mut self, path: &str) -> VlcResult<i32>;

    /// Mirrors `vlc_close(fd)`.
    fn close_drm_device(&mut self, fd: i32);

    /// Mirrors `gbm_create_device(fd)`.
    fn gbm_create_device(&mut self, fd: i32) -> Option<GbmDeviceHandle>;

    /// Mirrors `gbm_device_destroy(device)`.
    fn gbm_device_destroy(&mut self, device: GbmDeviceHandle);

    /// Mirrors `eglGetPlatformDisplay(EGL_PLATFORM_GBM_KHR, device, NULL)`.
    fn egl_get_platform_display(
        &mut self,
        platform: u32,
        native_display: GbmDeviceHandle,
    ) -> EglDisplayHandle;
}

/// Mirrors `vlc_gl_StrHasToken(extensions, token)`: checks for an exact
/// whitespace-delimited extension token (never matching mere substrings).
pub fn vlc_gl_str_has_token(extensions: &str, token: &str) -> bool {
    if token.is_empty() || token.contains(char::is_whitespace) {
        return false;
    }
    extensions.split_whitespace().any(|ext| ext == token)
}

/// Mirrors `OpenDeviceFd(const char **out_path)`: tries each default DRM path
/// in priority order and returns `(fd, path)` for the first device that opens.
pub fn open_device_fd<B: EglGbmBackend>(backend: &mut B) -> Option<(i32, &'static str)> {
    for &path in &DEFAULT_DRM_DEVICE_PATHS {
        if let Ok(fd) = backend.open_drm_device(path) {
            if fd >= 0 {
                return Some((fd, path));
            }
            backend.close_drm_device(fd);
        }
    }
    None
}

/// Mirrors `Open(struct vlc_egl_display *display)`.
///
/// Validates client extension support (`EGL_KHR_platform_gbm`), opens the
/// first available DRM device node, creates a GBM device, and obtains the
/// EGL GBM platform display, rolling back resources cleanly on any failure.
pub fn open<B: EglGbmBackend>(
    display: &mut VlcEglDisplay,
    backend: &mut B,
) -> VlcResult<()> {
    let extensions = backend
        .query_client_extensions()
        .ok_or_else(|| VlcError::Generic("eglQueryString(EGL_NO_DISPLAY, EGL_EXTENSIONS) returned NULL".into()))?;

    if !vlc_gl_str_has_token(extensions, EGL_KHR_PLATFORM_GBM_EXT) {
        return Err(VlcError::Unsupported(format!(
            "missing required extension {EGL_KHR_PLATFORM_GBM_EXT}"
        )));
    }

    let (fd, device_path) = open_device_fd(backend)
        .ok_or_else(|| VlcError::Generic("unable to open any DRM device node".into()))?;

    let device = match backend.gbm_create_device(fd) {
        Some(dev) if dev.is_valid() => dev,
        _ => {
            backend.close_drm_device(fd);
            return Err(VlcError::Generic("gbm_create_device failed".into()));
        }
    };

    let egl_display = backend.egl_get_platform_display(EGL_PLATFORM_GBM_KHR, device);
    if egl_display == EGL_NO_DISPLAY {
        backend.gbm_device_destroy(device);
        backend.close_drm_device(fd);
        return Err(VlcError::Generic("eglGetPlatformDisplay(EGL_PLATFORM_GBM_KHR) failed".into()));
    }

    display.display = egl_display;
    display.ops = Some(EGL_GBM_DISPLAY_OPS);
    display.sys = Some(GbmDisplaySys {
        device,
        fd,
        device_path: device_path.to_owned(),
    });
    display.info_logs.push(format!(
        "EGL using GBM platform on device {device_path} (fd={fd})"
    ));

    Ok(())
}

/// Mirrors `Close(struct vlc_egl_display *display)`.
///
/// Destroys the GBM device, closes the DRM file descriptor, and clears the
/// display handles.
pub fn close<B: EglGbmBackend>(
    display: &mut VlcEglDisplay,
    backend: &mut B,
) -> VlcResult<()> {
    let sys = display
        .sys
        .take()
        .ok_or_else(|| VlcError::InvalidArg("GBM display is not open".into()))?;

    if !sys.device.is_valid() || sys.fd < 0 {
        return Err(VlcError::InvalidArg(
            "invalid GBM device handle or DRM file descriptor".into(),
        ));
    }

    backend.gbm_device_destroy(sys.device);
    backend.close_drm_device(sys.fd);

    display.display = EGL_NO_DISPLAY;
    display.ops = None;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGbmBackend {
        extensions: Option<String>,
        openable_paths: Vec<(&'static str, i32)>,
        fail_gbm_create: bool,
        fail_egl_get_display: bool,
        closed_fds: Vec<i32>,
        destroyed_devices: Vec<GbmDeviceHandle>,
        last_platform_requested: Option<u32>,
    }

    impl EglGbmBackend for MockGbmBackend {
        fn query_client_extensions(&self) -> Option<&str> {
            self.extensions.as_deref()
        }

        fn open_drm_device(&mut self, path: &str) -> VlcResult<i32> {
            self.openable_paths
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, fd)| *fd)
                .ok_or_else(|| VlcError::NotFound(path.to_owned()))
        }

        fn close_drm_device(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn gbm_create_device(&mut self, fd: i32) -> Option<GbmDeviceHandle> {
            if self.fail_gbm_create {
                None
            } else {
                Some(GbmDeviceHandle(0x1000 + fd as u64))
            }
        }

        fn gbm_device_destroy(&mut self, device: GbmDeviceHandle) {
            self.destroyed_devices.push(device);
        }

        fn egl_get_platform_display(
            &mut self,
            platform: u32,
            native_display: GbmDeviceHandle,
        ) -> EglDisplayHandle {
            self.last_platform_requested = Some(platform);
            if self.fail_egl_get_display || !native_display.is_valid() {
                EGL_NO_DISPLAY
            } else {
                EglDisplayHandle(native_display.0 + 1)
            }
        }
    }

    #[test]
    fn token_matching_requires_exact_whitespace_delimited_token() {
        assert!(vlc_gl_str_has_token(
            "EGL_EXT_platform_base EGL_KHR_platform_gbm EGL_KHR_client_get_all_proc_addresses",
            EGL_KHR_PLATFORM_GBM_EXT
        ));
        assert!(!vlc_gl_str_has_token(
            "EGL_KHR_platform_gbm_extra EGL_EXT_platform_wayland",
            EGL_KHR_PLATFORM_GBM_EXT
        ));
        assert!(!vlc_gl_str_has_token("", EGL_KHR_PLATFORM_GBM_EXT));
        assert!(!vlc_gl_str_has_token("EGL_KHR_platform_gbm", ""));
    }

    #[test]
    fn open_fails_with_unsupported_or_generic_on_missing_extensions() {
        let mut display = VlcEglDisplay::new();
        let mut backend = MockGbmBackend::default();

        assert!(matches!(open(&mut display, &mut backend), Err(VlcError::Generic(_))));

        backend.extensions = Some("EGL_EXT_platform_wayland EGL_KHR_platform_x11".into());
        assert!(matches!(
            open(&mut display, &mut backend),
            Err(VlcError::Unsupported(_))
        ));
        assert!(!display.is_open());
    }

    #[test]
    fn open_and_close_select_first_available_drm_node_and_clean_up() {
        let mut display = VlcEglDisplay::new();
        let mut backend = MockGbmBackend {
            extensions: Some("EGL_EXT_platform_base EGL_KHR_platform_gbm".into()),
            openable_paths: vec![("/dev/dri/card0", 7), ("/dev/dri/card1", 9)],
            ..Default::default()
        };

        open(&mut display, &mut backend).expect("open should succeed on /dev/dri/card0");
        assert!(display.is_open());
        assert_eq!(backend.last_platform_requested, Some(EGL_PLATFORM_GBM_KHR));
        let sys = display.sys.as_ref().expect("sys must be populated");
        assert_eq!(sys.fd, 7);
        assert_eq!(sys.device_path, "/dev/dri/card0");
        assert_eq!(
            display.info_logs.last().map(String::as_str),
            Some("EGL using GBM platform on device /dev/dri/card0 (fd=7)")
        );

        close(&mut display, &mut backend).expect("close should release device and fd");
        assert!(!display.is_open());
        assert_eq!(display.display, EGL_NO_DISPLAY);
        assert_eq!(backend.destroyed_devices, vec![GbmDeviceHandle(0x1007)]);
        assert_eq!(backend.closed_fds, vec![7]);
    }

    #[test]
    fn open_rolls_back_fd_and_gbm_device_on_downstream_failures() {
        let mut display = VlcEglDisplay::new();
        let mut gbm_fail_backend = MockGbmBackend {
            extensions: Some("EGL_KHR_platform_gbm".into()),
            openable_paths: vec![("/dev/dri/renderD128", 11)],
            fail_gbm_create: true,
            ..Default::default()
        };

        assert!(matches!(
            open(&mut display, &mut gbm_fail_backend),
            Err(VlcError::Generic(_))
        ));
        assert_eq!(gbm_fail_backend.closed_fds, vec![11]);
        assert!(gbm_fail_backend.destroyed_devices.is_empty());
        assert!(!display.is_open());

        let mut egl_fail_backend = MockGbmBackend {
            extensions: Some("EGL_KHR_platform_gbm".into()),
            openable_paths: vec![("/dev/dri/renderD129", 15)],
            fail_egl_get_display: true,
            ..Default::default()
        };

        assert!(matches!(
            open(&mut display, &mut egl_fail_backend),
            Err(VlcError::Generic(_))
        ));
        assert_eq!(
            egl_fail_backend.destroyed_devices,
            vec![GbmDeviceHandle(0x100F)]
        );
        assert_eq!(egl_fail_backend.closed_fds, vec![15]);
        assert!(!display.is_open());
    }
}
