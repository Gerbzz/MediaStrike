//! Pure-Rust port of `videolan/vlc` `modules/hw/vaapi/decoder_device.c`.
//!
//! Upstream provenance:
//! - File: `modules/hw/vaapi/decoder_device.c`
//! - Copyright (C) 2017-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements VA-API decoder device initialization and teardown
//! across X11, Wayland, and DRM display backends, including NVDEC driver
//! rejection, default DRM render/card node probing, and RAII-safe native
//! display resource cleanup.

use crate::prelude::*;

/// Default DRM device nodes probed in order when no explicit device path is provided.
pub const DEFAULT_DRM_DEVICE_PATHS: [&str; 4] = [
    "/dev/dri/renderD128",
    "/dev/dri/card0",
    "/dev/dri/renderD129",
    "/dev/dri/card1",
];

/// Substring matched in `vaQueryVendorString` to reject VA-API NVDEC drivers.
pub const NVDEC_VENDOR_SUBSTRING: &str = "NVDEC";

/// Module subcategory matching `SUBCAT_VIDEO_VOUT`.
pub const SUBCAT_VIDEO_VOUT: &str = "video_vout";

/// Base module shortcut (`add_shortcut("vaapi", SHORTCUT)`).
pub const VAAPI_BASE_SHORTCUT: &str = "vaapi";

/// VA-API status code (`VAStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaStatus(pub i32);

impl VaStatus {
    /// `VA_STATUS_SUCCESS` (`0`).
    pub const SUCCESS: Self = Self(0);
    /// Generic operation failure.
    pub const ERROR_OPERATION_FAILED: Self = Self(-1);
    /// Invalid display handle.
    pub const ERROR_INVALID_DISPLAY: Self = Self(3);
    /// Unknown or unimplemented error.
    pub const ERROR_UNKNOWN: Self = Self(-1);

    /// Returns `true` when `self == VA_STATUS_SUCCESS`.
    pub const fn is_success(self) -> bool {
        self.0 == Self::SUCCESS.0
    }

    /// Human-readable error string mirroring `vaErrorStr(VAStatus)`.
    pub fn error_str(self) -> &'static str {
        match self.0 {
            0 => "success, no error",
            3 => "invalid VADisplay",
            -1 => "operation failed",
            _ => "unknown VA-API error",
        }
    }
}

/// Opaque VA-API display identifier (`VADisplay`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VaDisplay(pub usize);

/// Native display handle (`VANativeDisplay`) owned by a [`VaapiInstance`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaNativeDisplay {
    /// X11 `Display *` handle.
    X11(usize),
    /// DRM file descriptor (`int` / `intptr_t`).
    DrmFd(i32),
    /// Wayland `wl_display *` handle (not owned/closed by VAAPI).
    Wayland(usize),
}

/// Window system type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    /// X11 window (`VLC_WINDOW_TYPE_XID`).
    Xid,
    /// Wayland surface (`VLC_WINDOW_TYPE_WAYLAND`).
    Wayland,
    /// Direct / headless or other window type.
    Dummy,
}

/// Window display descriptor mirroring `vlc_window_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: Option<VlcWindowType>,
    /// X11 display string (`window->display.x11`).
    pub display_x11: Option<String>,
    /// Wayland display pointer/handle (`window->display.wl`).
    pub display_wl: Option<usize>,
}

/// Decoder device hardware acceleration type (`enum vlc_decoder_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcDecoderDeviceType {
    None,
    Vaapi,
}

/// Compiled/active VA-API backend variant matching `#if defined(HAVE_VA_X11) / HAVE_VA_WL / HAVE_VA_DRM`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaapiBackendKind {
    X11,
    Wayland,
    Drm,
}

impl VaapiBackendKind {
    /// Module probe priority (`PRIORITY`: 5 for X11/Wayland, 4 for DRM).
    pub const fn priority(self) -> i32 {
        match self {
            Self::X11 | Self::Wayland => 5,
            Self::Drm => 4,
        }
    }

    /// Module shortcut string (`SHORTCUT`).
    pub const fn shortcut(self) -> &'static str {
        match self {
            Self::X11 => "vaapi_x11",
            Self::Wayland => "vaapi_wl",
            Self::Drm => "vaapi_drm",
        }
    }

    /// Description suffix (`DESCRIPTION_SUFFIX`).
    pub const fn description_suffix(self) -> &'static str {
        match self {
            Self::X11 => "X11",
            Self::Wayland => "Wayland",
            Self::Drm => "DRM",
        }
    }

    /// Full VLC module description (`"VA-API decoder device for <SUFFIX>"`).
    pub fn module_description(self) -> String {
        format!("VA-API decoder device for {}", self.description_suffix())
    }

    /// Registered module shortcuts (`["vaapi", SHORTCUT]`).
    pub const fn shortcuts(self) -> [&'static str; 2] {
        [VAAPI_BASE_SHORTCUT, self.shortcut()]
    }
}

/// Callback type for destroying a native display (`vaapi_native_destroy_cb`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NativeDestroyKind {
    /// Calls `XCloseDisplay(native)`.
    X11CloseDisplay,
    /// Calls `vlc_close((intptr_t) native)`.
    DrmCloseFd,
}

/// Diagnostic log severity for `msg_Err`-style reporting.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VaapiLogLevel {
    Error,
}

/// Platform/driver operations required by `modules/hw/vaapi/decoder_device.c`.
///
/// Separates pure VLC VA-API lifecycle and error-handling logic from OS/libva FFI.
pub trait VaapiDriver {
    /// `vaInitialize(dpy, &major, &minor)`.
    fn va_initialize(&mut self, dpy: VaDisplay) -> Result<(i32, i32), VaStatus>;

    /// `vaQueryVendorString(dpy)`.
    fn va_query_vendor_string(&mut self, dpy: VaDisplay) -> Option<String>;

    /// `vaTerminate(dpy)`.
    fn va_terminate(&mut self, dpy: VaDisplay);

    /// `vlc_xlib_init(VLC_OBJECT(window))`.
    fn vlc_xlib_init(&mut self) -> bool;

    /// `XOpenDisplay(display_name)`.
    fn x_open_display(&mut self, display_name: Option<&str>) -> Option<usize>;

    /// `XCloseDisplay(native)`.
    fn x_close_display(&mut self, x11_display: usize);

    /// `vaGetDisplay(x11dpy)`.
    fn va_get_display_x11(&mut self, x11_display: usize) -> Option<VaDisplay>;

    /// `vlc_open(path, O_RDWR)`.
    fn vlc_open_rdwr(&mut self, path: &str) -> Option<i32>;

    /// `vlc_close(fd)`.
    fn vlc_close(&mut self, fd: i32);

    /// `vaGetDisplayDRM(drm_fd)`.
    fn va_get_display_drm(&mut self, drm_fd: i32) -> Option<VaDisplay>;

    /// `vaGetDisplayWl(wl_display)`.
    fn va_get_display_wl(&mut self, wl_display: usize) -> Option<VaDisplay>;

    /// Optional error message sink (`msg_Err`).
    fn log_msg(&mut self, _level: VaapiLogLevel, _message: &str) {}
}

/// Active VA-API instance state (`struct vaapi_instance`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VaapiInstance {
    pub dpy: VaDisplay,
    pub native: Option<VaNativeDisplay>,
    pub native_destroy_cb: Option<NativeDestroyKind>,
    pub major_version: i32,
    pub minor_version: i32,
    pub vendor: Option<String>,
}

/// VLC decoder device operations table (`struct vlc_decoder_device_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDecoderDeviceOps {
    pub has_close: bool,
}

pub const VAAPI_DEVICE_OPS: VlcDecoderDeviceOps = VlcDecoderDeviceOps { has_close: true };

/// VLC decoder device handle (`vlc_decoder_device`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub ops: Option<VlcDecoderDeviceOps>,
    pub sys: Option<VaapiInstance>,
    pub device_type: VlcDecoderDeviceType,
    pub opaque: Option<VaDisplay>,
}

impl Default for VlcDecoderDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcDecoderDevice {
    /// Creates an uninitialized decoder device handle.
    pub const fn new() -> Self {
        Self {
            ops: None,
            sys: None,
            device_type: VlcDecoderDeviceType::None,
            opaque: None,
        }
    }
}

fn invoke_native_destroy<D: VaapiDriver>(
    driver: &mut D,
    native: Option<VaNativeDisplay>,
    destroy_cb: Option<NativeDestroyKind>,
) {
    if let (Some(native_handle), Some(cb)) = (native, destroy_cb) {
        match (cb, native_handle) {
            (NativeDestroyKind::X11CloseDisplay, VaNativeDisplay::X11(dpy)) => {
                driver.x_close_display(dpy);
            }
            (NativeDestroyKind::DrmCloseFd, VaNativeDisplay::DrmFd(fd)) => {
                driver.vlc_close(fd);
            }
            _ => {}
        }
    }
}

/// Initializes a `VaapiInstance` (`vaapi_InitializeInstance`).
///
/// If initialization fails or the vendor string contains `"NVDEC"`, this
/// terminates `dpy` and invokes `native_destroy_cb` on `native` before
/// returning `Err`.
pub fn vaapi_initialize_instance<D: VaapiDriver>(
    driver: &mut D,
    dpy: VaDisplay,
    native: Option<VaNativeDisplay>,
    native_destroy_cb: Option<NativeDestroyKind>,
) -> VlcResult<VaapiInstance> {
    let (major_version, minor_version) = match driver.va_initialize(dpy) {
        Ok(ver) => ver,
        Err(status) => {
            driver.log_msg(
                VaapiLogLevel::Error,
                &format!("vaInitialize: {}", status.error_str()),
            );
            driver.va_terminate(dpy);
            invoke_native_destroy(driver, native, native_destroy_cb);
            return Err(VlcError::Generic(format!(
                "vaInitialize: {}",
                status.error_str()
            )));
        }
    };

    let vendor = driver.va_query_vendor_string(dpy);
    if let Some(ref vendor_str) = vendor
        && vendor_str.contains(NVDEC_VENDOR_SUBSTRING)
    {
        driver.log_msg(
            VaapiLogLevel::Error,
            &format!("Rejecting VA-API NVDEC driver: {vendor_str}"),
        );
        driver.va_terminate(dpy);
        invoke_native_destroy(driver, native, native_destroy_cb);
        return Err(VlcError::Unsupported(format!(
            "Rejecting VA-API NVDEC driver: {vendor_str}"
        )));
    }

    Ok(VaapiInstance {
        dpy,
        native,
        native_destroy_cb,
        major_version,
        minor_version,
        vendor,
    })
}

/// Destroys a `VaapiInstance` (`vaapi_DestroyInstance`), terminating the `VADisplay`
/// and cleaning up the native display holder if present.
pub fn vaapi_destroy_instance<D: VaapiDriver>(driver: &mut D, inst: VaapiInstance) {
    driver.va_terminate(inst.dpy);
    invoke_native_destroy(driver, inst.native, inst.native_destroy_cb);
}

/// Initializes a VA-API instance from an X11 window (`x11_init_vaapi_instance`).
pub fn x11_init_vaapi_instance<D: VaapiDriver>(
    driver: &mut D,
    window: &VlcWindow,
) -> VlcResult<(VaapiInstance, VaDisplay)> {
    if !driver.vlc_xlib_init() {
        return Err(VlcError::Generic("vlc_xlib_init failed".to_string()));
    }

    let Some(x11_dpy) = driver.x_open_display(window.display_x11.as_deref()) else {
        return Err(VlcError::Generic("XOpenDisplay failed".to_string()));
    };

    let Some(vadpy) = driver.va_get_display_x11(x11_dpy) else {
        driver.x_close_display(x11_dpy);
        return Err(VlcError::Generic("vaGetDisplay(X11) failed".to_string()));
    };

    let inst = vaapi_initialize_instance(
        driver,
        vadpy,
        Some(VaNativeDisplay::X11(x11_dpy)),
        Some(NativeDestroyKind::X11CloseDisplay),
    )?;
    Ok((inst, vadpy))
}

/// Gets and initializes a `VADisplay` from a DRM device node (`vaapi_InitializeInstanceDRM`).
///
/// If `device` is `None`, probes [`DEFAULT_DRM_DEVICE_PATHS`] in order.
pub fn vaapi_initialize_instance_drm<D: VaapiDriver>(
    driver: &mut D,
    device: Option<&str>,
) -> VlcResult<(VaapiInstance, VaDisplay)> {
    let single_device = [device.unwrap_or_default()];
    let paths: &[&str] = if device.is_some() {
        &single_device
    } else {
        &DEFAULT_DRM_DEVICE_PATHS
    };

    for &path in paths {
        let Some(drm_fd) = driver.vlc_open_rdwr(path) else {
            continue;
        };
        if drm_fd < 0 {
            continue;
        }

        if let Some(dpy) = driver.va_get_display_drm(drm_fd) {
            if let Ok(va_inst) = vaapi_initialize_instance(
                driver,
                dpy,
                Some(VaNativeDisplay::DrmFd(drm_fd)),
                Some(NativeDestroyKind::DrmCloseFd),
            ) {
                return Ok((va_inst, dpy));
            }
            // Note: vaapi_initialize_instance already closed drm_fd via native_destroy_cb on error.
        } else {
            driver.vlc_close(drm_fd);
        }
    }

    Err(VlcError::NotFound(
        "no usable VA-API DRM device found".to_string(),
    ))
}

/// Initializes a VA-API instance using default DRM device nodes (`drm_init_vaapi_instance`).
pub fn drm_init_vaapi_instance<D: VaapiDriver>(
    driver: &mut D,
) -> VlcResult<(VaapiInstance, VaDisplay)> {
    vaapi_initialize_instance_drm(driver, None)
}

/// Initializes a VA-API instance from a Wayland window (`wl_init_vaapi_instance`).
pub fn wl_init_vaapi_instance<D: VaapiDriver>(
    driver: &mut D,
    window: &VlcWindow,
) -> VlcResult<(VaapiInstance, VaDisplay)> {
    let wl_dpy = window
        .display_wl
        .ok_or_else(|| VlcError::InvalidArg("missing Wayland display handle".to_string()))?;

    let Some(vadpy) = driver.va_get_display_wl(wl_dpy) else {
        return Err(VlcError::Generic("vaGetDisplayWl failed".to_string()));
    };

    let inst = vaapi_initialize_instance(driver, vadpy, None, None)?;
    Ok((inst, vadpy))
}

/// Opens a VA-API decoder device for the given backend kind (`Open`).
pub fn open_decoder_device<D: VaapiDriver>(
    driver: &mut D,
    backend: VaapiBackendKind,
    device: &mut VlcDecoderDevice,
    window: Option<&VlcWindow>,
) -> VlcResult<()> {
    let result = match backend {
        VaapiBackendKind::X11 => match window {
            Some(win) if win.window_type == Some(VlcWindowType::Xid) => {
                x11_init_vaapi_instance(driver, win)
            }
            _ => Err(VlcError::Generic(
                "X11 backend requires VLC_WINDOW_TYPE_XID window".to_string(),
            )),
        },
        VaapiBackendKind::Wayland => match window {
            Some(win) if win.window_type == Some(VlcWindowType::Wayland) => {
                wl_init_vaapi_instance(driver, win)
            }
            _ => Err(VlcError::Generic(
                "Wayland backend requires VLC_WINDOW_TYPE_WAYLAND window".to_string(),
            )),
        },
        VaapiBackendKind::Drm => drm_init_vaapi_instance(driver),
    };

    let (vainst, vadpy) = result.map_err(|_| VlcError::Generic("VA-API Open failed".to_string()))?;

    device.ops = Some(VAAPI_DEVICE_OPS);
    device.sys = Some(vainst);
    device.device_type = VlcDecoderDeviceType::Vaapi;
    device.opaque = Some(vadpy);
    Ok(())
}

/// Closes a previously opened VA-API decoder device (`Close`).
pub fn close_decoder_device<D: VaapiDriver>(driver: &mut D, device: &mut VlcDecoderDevice) {
    if let Some(inst) = device.sys.take() {
        vaapi_destroy_instance(driver, inst);
    }
    device.ops = None;
    device.opaque = None;
    device.device_type = VlcDecoderDeviceType::None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockVaDriver {
        xlib_ok: bool,
        x_open_result: Option<usize>,
        x11_va_display: Option<VaDisplay>,
        wl_va_display: Option<VaDisplay>,
        drm_open_fds: HashMap<String, i32>,
        drm_va_displays: HashMap<i32, VaDisplay>,
        init_results: HashMap<VaDisplay, Result<(i32, i32), VaStatus>>,
        vendors: HashMap<VaDisplay, String>,
        terminated: Vec<VaDisplay>,
        closed_x11: Vec<usize>,
        closed_fds: Vec<i32>,
        logs: Vec<String>,
    }

    impl VaapiDriver for MockVaDriver {
        fn va_initialize(&mut self, dpy: VaDisplay) -> Result<(i32, i32), VaStatus> {
            self.init_results
                .get(&dpy)
                .cloned()
                .unwrap_or(Ok((1, 20)))
        }

        fn va_query_vendor_string(&mut self, dpy: VaDisplay) -> Option<String> {
            self.vendors.get(&dpy).cloned()
        }

        fn va_terminate(&mut self, dpy: VaDisplay) {
            self.terminated.push(dpy);
        }

        fn vlc_xlib_init(&mut self) -> bool {
            self.xlib_ok
        }

        fn x_open_display(&mut self, _display_name: Option<&str>) -> Option<usize> {
            self.x_open_result
        }

        fn x_close_display(&mut self, x11_display: usize) {
            self.closed_x11.push(x11_display);
        }

        fn va_get_display_x11(&mut self, _x11_display: usize) -> Option<VaDisplay> {
            self.x11_va_display
        }

        fn vlc_open_rdwr(&mut self, path: &str) -> Option<i32> {
            self.drm_open_fds.get(path).copied()
        }

        fn vlc_close(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn va_get_display_drm(&mut self, drm_fd: i32) -> Option<VaDisplay> {
            self.drm_va_displays.get(&drm_fd).copied()
        }

        fn va_get_display_wl(&mut self, _wl_display: usize) -> Option<VaDisplay> {
            self.wl_va_display
        }

        fn log_msg(&mut self, _level: VaapiLogLevel, message: &str) {
            self.logs.push(message.to_string());
        }
    }

    #[test]
    fn backend_metadata_matches_upstream() {
        assert_eq!(VaapiBackendKind::X11.priority(), 5);
        assert_eq!(VaapiBackendKind::Wayland.priority(), 5);
        assert_eq!(VaapiBackendKind::Drm.priority(), 4);
        assert_eq!(
            VaapiBackendKind::X11.shortcuts(),
            ["vaapi", "vaapi_x11"]
        );
        assert_eq!(
            VaapiBackendKind::Wayland.shortcuts(),
            ["vaapi", "vaapi_wl"]
        );
        assert_eq!(
            VaapiBackendKind::Drm.shortcuts(),
            ["vaapi", "vaapi_drm"]
        );
        assert_eq!(
            VaapiBackendKind::Drm.module_description(),
            "VA-API decoder device for DRM"
        );
    }

    #[test]
    fn nvdec_vendor_is_rejected_and_cleans_up_resources() {
        let mut drv = MockVaDriver::default();
        let dpy = VaDisplay(0x1234);
        drv.vendors
            .insert(dpy, "NVDEC-VAAPI driver 1.0".to_string());

        let err = vaapi_initialize_instance(
            &mut drv,
            dpy,
            Some(VaNativeDisplay::DrmFd(42)),
            Some(NativeDestroyKind::DrmCloseFd),
        )
        .unwrap_err();

        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(drv.terminated, vec![dpy]);
        assert_eq!(drv.closed_fds, vec![42]);
        assert!(
            drv.logs
                .iter()
                .any(|m| m.contains("Rejecting VA-API NVDEC driver"))
        );
    }

    #[test]
    fn drm_probe_falls_back_across_default_nodes_and_closes_failed_fds() {
        let mut drv = MockVaDriver::default();
        // renderD128 fails va_initialize, card0 fails vaGetDisplayDRM, renderD129 succeeds.
        drv.drm_open_fds
            .insert("/dev/dri/renderD128".to_string(), 10);
        drv.drm_open_fds.insert("/dev/dri/card0".to_string(), 11);
        drv.drm_open_fds
            .insert("/dev/dri/renderD129".to_string(), 12);

        let bad_dpy = VaDisplay(100);
        let good_dpy = VaDisplay(200);
        drv.drm_va_displays.insert(10, bad_dpy);
        drv.drm_va_displays.insert(12, good_dpy);
        drv.init_results
            .insert(bad_dpy, Err(VaStatus::ERROR_INVALID_DISPLAY));
        drv.vendors
            .insert(good_dpy, "Intel iHD driver".to_string());

        let mut dev = VlcDecoderDevice::new();
        open_decoder_device(&mut drv, VaapiBackendKind::Drm, &mut dev, None).unwrap();

        assert_eq!(dev.device_type, VlcDecoderDeviceType::Vaapi);
        assert_eq!(dev.opaque, Some(good_dpy));
        assert_eq!(drv.terminated, vec![bad_dpy]);
        assert_eq!(drv.closed_fds, vec![10, 11]);

        close_decoder_device(&mut drv, &mut dev);
        assert_eq!(dev.device_type, VlcDecoderDeviceType::None);
        assert_eq!(dev.opaque, None);
        assert_eq!(drv.terminated, vec![bad_dpy, good_dpy]);
        assert_eq!(drv.closed_fds, vec![10, 11, 12]);
    }

    #[test]
    fn x11_and_wayland_open_and_close_lifecycle() {
        let mut drv = MockVaDriver {
            xlib_ok: true,
            x_open_result: Some(0xABCD),
            x11_va_display: Some(VaDisplay(1)),
            wl_va_display: Some(VaDisplay(2)),
            ..Default::default()
        };

        let x11_win = VlcWindow {
            window_type: Some(VlcWindowType::Xid),
            display_x11: Some(":0".to_string()),
            display_wl: None,
        };
        let mut dev = VlcDecoderDevice::new();
        open_decoder_device(&mut drv, VaapiBackendKind::X11, &mut dev, Some(&x11_win)).unwrap();
        assert_eq!(dev.opaque, Some(VaDisplay(1)));
        close_decoder_device(&mut drv, &mut dev);
        assert_eq!(drv.terminated, vec![VaDisplay(1)]);
        assert_eq!(drv.closed_x11, vec![0xABCD]);

        let wl_win = VlcWindow {
            window_type: Some(VlcWindowType::Wayland),
            display_x11: None,
            display_wl: Some(0x9999),
        };
        open_decoder_device(&mut drv, VaapiBackendKind::Wayland, &mut dev, Some(&wl_win)).unwrap();
        assert_eq!(dev.opaque, Some(VaDisplay(2)));
        close_decoder_device(&mut drv, &mut dev);
        assert_eq!(drv.terminated, vec![VaDisplay(1), VaDisplay(2)]);
    }
}
