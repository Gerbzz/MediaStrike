//! Pure-Rust port of `videolan/vlc` `modules/hw/vdpau/device.c`
//! — VDPAU decoder device instance management for VLC.
//!
//! Upstream source: `modules/hw/vdpau/device.c` (~129 LOC).
//! Copyright (C) 2013-2021 Rémi Denis-Courmont (VideoLAN).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// Upstream VLC return code: success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// Upstream VLC return code: generic error (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;
/// Upstream VLC return code: out of memory (`VLC_ENOMEM`).
pub const VLC_ENOMEM: i32 = -12;
/// Upstream VLC return code: operation not supported (`VLC_ENOTSUP`).
pub const VLC_ENOTSUP: i32 = -95;

/// POSIX `ENOBUFS` errno value used when `XOpenDisplay` fails (`-ENOBUFS`).
pub const ERRNO_ENOBUFS: i32 = 105;
/// POSIX `EACCES` errno value used when VA-API-backed VDPAU is rejected (`-EACCES`).
pub const ERRNO_EACCES: i32 = 13;

/// `VdpStatus` success constant (`VDP_STATUS_OK`).
pub const VDP_STATUS_OK: u32 = 0;

/// Module subcategory constant (`SUBCAT_VIDEO_VOUT`).
pub const SUBCAT_VIDEO_VOUT: u32 = 201;

/// Module metadata matching `vlc_module_begin()` in `modules/hw/vdpau/device.c`.
pub const MODULE_DESCRIPTION: &str = "VDPAU decoder device";
pub const MODULE_CAPABILITY: &str = "decoder device";
pub const MODULE_PRIORITY: i32 = 3;
pub const MODULE_SHORTCUT: &str = "vdpau";
pub const MODULE_SUBCATEGORY: u32 = SUBCAT_VIDEO_VOUT;

/// Rejected information-string substring (`strstr(infos, "VAAPI") != NULL`).
pub const VAAPI_BLACKLIST_SUBSTR: &str = "VAAPI";

/// Opaque X11 window ID (`Window` / `uintptr_t`).
pub type X11Window = u64;

/// Opaque X11 display handle (`Display *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct X11Display(pub u64);

/// Minimal X11 window attributes (`XWindowAttributes`) needed by `ScreenNumberOfWindow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XWindowAttributes {
    pub root: X11Window,
}

/// VDPAU status code (`VdpStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdpStatus(pub u32);

impl VdpStatus {
    pub const OK: Self = Self(VDP_STATUS_OK);

    pub const fn is_ok(self) -> bool {
        self.0 == VDP_STATUS_OK
    }
}

/// Opaque VDPAU library/context handle (`vdp_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VdpHandle(pub u64);

/// VDPAU device handle (`VdpDevice`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VdpDeviceId(pub u32);

/// VLC VDPAU device pair (`struct vlc_vdp_device`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcVdpDevice {
    pub vdp: VdpHandle,
    pub device: VdpDeviceId,
}

/// Internal VDPAU instance state (`vdp_instance_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VdpInstance {
    pub display: X11Display,
    pub device: VlcVdpDevice,
}

/// Window backend type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Xid,
    Hwnd,
    NsObject,
    Wayland,
    Other,
}

/// Window descriptor passed to `Open(vlc_decoder_device *, vlc_window_t *)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display_x11: Option<String>,
    pub handle_xid: X11Window,
}

impl VlcWindow {
    pub fn new_xid(display_x11: Option<String>, handle_xid: X11Window) -> Self {
        Self {
            window_type: VlcWindowType::Xid,
            display_x11,
            handle_xid,
        }
    }
}

/// Decoder device kind (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcDecoderDeviceType {
    #[default]
    None,
    Vdpau,
    Vaapi,
    Dxva2,
    D3d11va,
    Nvdec,
    Other,
}

/// Operations descriptor (`struct vlc_decoder_device_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDecoderDeviceOps {
    pub has_close: bool,
}

/// Default operations table matching `static const struct vlc_decoder_device_operations ops`.
pub const VDPAU_DECODER_DEVICE_OPS: VlcDecoderDeviceOps = VlcDecoderDeviceOps { has_close: true };

/// Error returned by VDPAU decoder device opening, preserving exact C error codes.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VdpOpenError {
    pub code: i32,
    pub reason: String,
}

impl VdpOpenError {
    pub fn new(code: i32, reason: impl Into<String>) -> Self {
        Self {
            code,
            reason: reason.into(),
        }
    }

    pub fn into_vlc_error(self) -> VlcError {
        match self.code {
            VLC_ENOTSUP => VlcError::Unsupported(self.reason),
            VLC_ENOMEM => VlcError::NoMem,
            _ => VlcError::Generic(format!("code {}: {}", self.code, self.reason)),
        }
    }
}

impl fmt::Display for VdpOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VDPAU device error ({}): {}", self.code, self.reason)
    }
}

impl std::error::Error for VdpOpenError {}

impl From<VdpOpenError> for VlcError {
    fn from(err: VdpOpenError) -> Self {
        err.into_vlc_error()
    }
}

/// Safe trait abstracting the Xlib and `libvdpau` calls made by `device.c`.
pub trait VdpauX11Backend {
    /// Initializes Xlib thread safety (`vlc_xlib_init`).
    fn vlc_xlib_init(&mut self) -> bool;

    /// Opens an X11 display (`XOpenDisplay`).
    fn x_open_display(&mut self, name: Option<&str>) -> Option<X11Display>;

    /// Closes an X11 display (`XCloseDisplay`).
    fn x_close_display(&mut self, display: X11Display);

    /// Queries X11 window attributes (`XGetWindowAttributes`).
    fn x_get_window_attributes(
        &self,
        display: X11Display,
        window: X11Window,
    ) -> Option<XWindowAttributes>;

    /// Returns the number of screens on `display` (`ScreenCount`).
    fn screen_count(&self, display: X11Display) -> i32;

    /// Returns the root window for screen `screen_num` (`RootWindow`).
    fn root_window(&self, display: X11Display, screen_num: i32) -> Option<X11Window>;

    /// Creates a VDPAU instance on the given X11 display and screen (`vdp_create_x11`).
    fn vdp_create_x11(
        &mut self,
        display: X11Display,
        screen: i32,
    ) -> Result<VlcVdpDevice, VdpStatus>;

    /// Queries the VDPAU driver information string (`vdp_get_information_string`).
    fn vdp_get_information_string(&self, vdp: VdpHandle) -> Result<String, VdpStatus>;

    /// Destroys a VDPAU device (`vdp_device_destroy`).
    fn vdp_device_destroy(&mut self, vdp: VdpHandle, device: VdpDeviceId);

    /// Destroys the VDPAU X11 wrapper (`vdp_destroy_x11`).
    fn vdp_destroy_x11(&mut self, vdp: VdpHandle);
}

/// Pure-Rust representation of `vlc_decoder_device` configured by `Open` / torn down by `Close`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub ops: Option<VlcDecoderDeviceOps>,
    pub sys: Option<VdpInstance>,
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<VlcVdpDevice>,
    pub info_logs: Vec<String>,
}

impl Default for VlcDecoderDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDecoderDevice {
    pub const fn new() -> Self {
        Self {
            ops: None,
            sys: None,
            device_type: VlcDecoderDeviceType::None,
            opaque: None,
            info_logs: Vec::new(),
        }
    }
}

/// Resolves the X11 screen number containing `window` (`ScreenNumberOfWindow`).
///
/// Iterates `0..ScreenCount(dpy)` and compares `RootWindow(dpy, num) == attrs.root`.
/// Returns `-1` when no matching screen root is found.
pub fn screen_number_of_window<B: VdpauX11Backend>(
    backend: &B,
    display: X11Display,
    window: X11Window,
) -> i32 {
    let Some(attrs) = backend.x_get_window_attributes(display, window) else {
        return -1;
    };

    let count = backend.screen_count(display);
    for num in 0..count {
        if backend.root_window(display, num) == Some(attrs.root) {
            return num;
        }
    }

    -1
}

/// Opens and binds a VDPAU decoder device onto `device` for `window` (`Open`).
///
/// Faithfully reproduces all validation, cleanup, and error-code paths from
/// `modules/hw/vdpau/device.c`:
/// - `VLC_ENOTSUP` if `window` is `None`, not `VlcWindowType::Xid`, or `vlc_xlib_init` fails.
/// - `-ENOBUFS` if `XOpenDisplay` returns `None`.
/// - `VLC_EGENERIC` if `ScreenNumberOfWindow < 0` or `vdp_create_x11 != VDP_STATUS_OK`
///   (closing the X11 display before returning).
/// - `-EACCES` if `vdp_get_information_string` succeeds and contains `"VAAPI"`
///   (destroying the VDPAU device, destroying X11 VDPAU handle, and closing display).
pub fn open<B: VdpauX11Backend>(
    backend: &mut B,
    device: &mut VlcDecoderDevice,
    window: Option<&VlcWindow>,
) -> Result<(), VdpOpenError> {
    let Some(window) = window else {
        return Err(VdpOpenError::new(
            VLC_ENOTSUP,
            "decoder device requires a window",
        ));
    };

    if window.window_type != VlcWindowType::Xid {
        return Err(VdpOpenError::new(
            VLC_ENOTSUP,
            "window type is not VLC_WINDOW_TYPE_XID",
        ));
    }

    if !backend.vlc_xlib_init() {
        return Err(VdpOpenError::new(VLC_ENOTSUP, "vlc_xlib_init failed"));
    }

    let Some(display) = backend.x_open_display(window.display_x11.as_deref()) else {
        return Err(VdpOpenError::new(
            -ERRNO_ENOBUFS,
            "XOpenDisplay failed",
        ));
    };

    let num = screen_number_of_window(backend, display, window.handle_xid);
    if num < 0 {
        backend.x_close_display(display);
        return Err(VdpOpenError::new(
            VLC_EGENERIC,
            "failed to resolve X11 screen number for window",
        ));
    }

    let vdp_device = match backend.vdp_create_x11(display, num) {
        Ok(dev) => dev,
        Err(status) => {
            backend.x_close_display(display);
            return Err(VdpOpenError::new(
                VLC_EGENERIC,
                format!("vdp_create_x11 failed with status {}", status.0),
            ));
        }
    };

    if let Ok(infos) = backend.vdp_get_information_string(vdp_device.vdp) {
        if infos.contains(VAAPI_BLACKLIST_SUBSTR) {
            backend.vdp_device_destroy(vdp_device.vdp, vdp_device.device);
            backend.vdp_destroy_x11(vdp_device.vdp);
            backend.x_close_display(display);
            return Err(VdpOpenError::new(
                -ERRNO_EACCES,
                format!("rejected VAAPI-backed VDPAU driver: {infos}"),
            ));
        }

        device.info_logs.push(format!("Using {infos}"));
    }

    let instance = VdpInstance {
        display,
        device: vdp_device,
    };

    device.ops = Some(VDPAU_DECODER_DEVICE_OPS);
    device.sys = Some(instance);
    device.device_type = VlcDecoderDeviceType::Vdpau;
    device.opaque = Some(instance.device);
    Ok(())
}

/// Closes the VDPAU decoder device and releases all X11 and VDPAU resources (`Close`).
pub fn close<B: VdpauX11Backend>(backend: &mut B, device: &mut VlcDecoderDevice) {
    if let Some(vi) = device.sys.take() {
        backend.vdp_device_destroy(vi.device.vdp, vi.device.device);
        backend.vdp_destroy_x11(vi.device.vdp);
        backend.x_close_display(vi.display);
    }
    device.ops = None;
    device.opaque = None;
    device.device_type = VlcDecoderDeviceType::None;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVdpauBackend {
        xlib_ok: bool,
        open_display_ok: bool,
        screen_roots: Vec<X11Window>,
        window_root: Option<X11Window>,
        create_status: Result<(), VdpStatus>,
        info_string: Result<String, VdpStatus>,
        events: Vec<&'static str>,
    }

    impl MockVdpauBackend {
        fn healthy() -> Self {
            Self {
                xlib_ok: true,
                open_display_ok: true,
                screen_roots: vec![100, 200],
                window_root: Some(200),
                create_status: Ok(()),
                info_string: Ok("NVIDIA VDPAU Driver Shared Library  550.54".to_string()),
                events: Vec::new(),
            }
        }
    }

    impl VdpauX11Backend for MockVdpauBackend {
        fn vlc_xlib_init(&mut self) -> bool {
            self.events.push("vlc_xlib_init");
            self.xlib_ok
        }

        fn x_open_display(&mut self, _name: Option<&str>) -> Option<X11Display> {
            self.events.push("XOpenDisplay");
            self.open_display_ok.then_some(X11Display(1))
        }

        fn x_close_display(&mut self, _display: X11Display) {
            self.events.push("XCloseDisplay");
        }

        fn x_get_window_attributes(
            &self,
            _display: X11Display,
            _window: X11Window,
        ) -> Option<XWindowAttributes> {
            self.window_root.map(|root| XWindowAttributes { root })
        }

        fn screen_count(&self, _display: X11Display) -> i32 {
            self.screen_roots.len() as i32
        }

        fn root_window(&self, _display: X11Display, screen_num: i32) -> Option<X11Window> {
            self.screen_roots.get(screen_num as usize).copied()
        }

        fn vdp_create_x11(
            &mut self,
            _display: X11Display,
            screen: i32,
        ) -> Result<VlcVdpDevice, VdpStatus> {
            self.events.push("vdp_create_x11");
            assert_eq!(screen, 1);
            self.create_status.map(|()| VlcVdpDevice {
                vdp: VdpHandle(42),
                device: VdpDeviceId(7),
            })
        }

        fn vdp_get_information_string(&self, _vdp: VdpHandle) -> Result<String, VdpStatus> {
            self.info_string.clone()
        }

        fn vdp_device_destroy(&mut self, _vdp: VdpHandle, _device: VdpDeviceId) {
            self.events.push("vdp_device_destroy");
        }

        fn vdp_destroy_x11(&mut self, _vdp: VdpHandle) {
            self.events.push("vdp_destroy_x11");
        }
    }

    #[test]
    fn open_and_close_lifecycle_succeeds() {
        let mut backend = MockVdpauBackend::healthy();
        let mut device = VlcDecoderDevice::new();
        let window = VlcWindow::new_xid(Some(":0".to_string()), 999);

        open(&mut backend, &mut device, Some(&window)).expect("open should succeed");
        assert_eq!(device.device_type, VlcDecoderDeviceType::Vdpau);
        assert_eq!(device.ops, Some(VDPAU_DECODER_DEVICE_OPS));
        assert_eq!(
            device.opaque,
            Some(VlcVdpDevice {
                vdp: VdpHandle(42),
                device: VdpDeviceId(7),
            })
        );
        assert_eq!(
            device.info_logs,
            vec!["Using NVIDIA VDPAU Driver Shared Library  550.54"]
        );

        close(&mut backend, &mut device);
        assert_eq!(device.device_type, VlcDecoderDeviceType::None);
        assert!(device.sys.is_none());
        assert_eq!(
            backend.events,
            vec![
                "vlc_xlib_init",
                "XOpenDisplay",
                "vdp_create_x11",
                "vdp_device_destroy",
                "vdp_destroy_x11",
                "XCloseDisplay",
            ]
        );
    }

    #[test]
    fn rejects_vaapi_driver_with_eacces_and_cleans_up() {
        let mut backend = MockVdpauBackend::healthy();
        backend.info_string = Ok("OpenGL/VAAPI backend for VDPAU".to_string());
        let mut device = VlcDecoderDevice::new();
        let window = VlcWindow::new_xid(None, 55);

        let err = open(&mut backend, &mut device, Some(&window)).unwrap_err();
        assert_eq!(err.code, -ERRNO_EACCES);
        assert_eq!(device.device_type, VlcDecoderDeviceType::None);
        assert_eq!(
            backend.events,
            vec![
                "vlc_xlib_init",
                "XOpenDisplay",
                "vdp_create_x11",
                "vdp_device_destroy",
                "vdp_destroy_x11",
                "XCloseDisplay",
            ]
        );
    }

    #[test]
    fn rejects_invalid_window_and_display_failures() {
        let mut backend = MockVdpauBackend::healthy();
        let mut device = VlcDecoderDevice::new();

        let err_none = open(&mut backend, &mut device, None).unwrap_err();
        assert_eq!(err_none.code, VLC_ENOTSUP);

        let non_xid = VlcWindow {
            window_type: VlcWindowType::Wayland,
            display_x11: None,
            handle_xid: 1,
        };
        let err_type = open(&mut backend, &mut device, Some(&non_xid)).unwrap_err();
        assert_eq!(err_type.code, VLC_ENOTSUP);

        backend.open_display_ok = false;
        let xid_win = VlcWindow::new_xid(Some(":1".to_string()), 1);
        let err_dpy = open(&mut backend, &mut device, Some(&xid_win)).unwrap_err();
        assert_eq!(err_dpy.code, -ERRNO_ENOBUFS);
    }

    #[test]
    fn screen_number_of_window_handles_missing_root() {
        let mut backend = MockVdpauBackend::healthy();
        assert_eq!(screen_number_of_window(&backend, X11Display(1), 10), 1);

        backend.window_root = Some(999);
        assert_eq!(screen_number_of_window(&backend, X11Display(1), 10), -1);

        let mut device = VlcDecoderDevice::new();
        let xid_win = VlcWindow::new_xid(None, 10);
        let err = open(&mut backend, &mut device, Some(&xid_win)).unwrap_err();
        assert_eq!(err.code, VLC_EGENERIC);
        assert!(backend.events.contains(&"XCloseDisplay"));
    }
}
