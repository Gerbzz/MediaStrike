//! Pure-Rust port of `videolan/vlc` `modules/video_output/kms.c`.
//!
//! Upstream source: `modules/video_output/kms.c` (~497 LOC).
//! Upstream VLC project provenance: LGPL-2.1-or-later / GPL-2.0-or-later
//! (original `kms.c` file notice: Copyright © 2018 Intel Corporation,
//! Copyright © 2021 Videolabs, MIT-licensed module within `videolan/vlc`).
//!
//! Implements the Linux Kernel Mode Setting (KMS / DRM) `vout window` provider:
//! device opening, DRM version & universal-plane capability negotiation,
//! connector/encoder/CRTC discovery (`FindCRTC`, `SetupDevice`, `UpdateOutputs`),
//! dumb framebuffer allocation & mode setting (`WindowEnable`), CRTC state
//! restoration (`WindowDisable`), and teardown (`WindowClose`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Module option name for the DRM device path (`KMS_DEVICE_VAR`).
pub const KMS_DEVICE_VAR: &str = "kms-device";

/// Human-readable option label for the DRM framebuffer device (`DEVICE_TEXT`).
pub const DEVICE_TEXT: &str = "Framebuffer device";

/// Detailed option help text for the DRM framebuffer device (`DEVICE_LONGTEXT`).
pub const DEVICE_LONGTEXT: &str =
    "Framebuffer device to use for rendering (usually /dev/dri/card0 or /dev/drm0).";

/// Module option name for selecting a specific DRM connector.
pub const KMS_CONNECTOR_VAR: &str = "kms-connector";

/// Human-readable option label for the DRM connector (`KMS_CONNECTOR_TEXT`).
pub const KMS_CONNECTOR_TEXT: &str = "DRM Connector";

/// Detailed option help text for the DRM connector (`KMS_CONNECTOR_LONGTEXT`).
pub const KMS_CONNECTOR_LONGTEXT: &str = "The DRM connector to use, using the naming conn-i where <conn> is the connector type name and <i> is the connector type id";

/// Default DRM directory (`DRM_DIR_NAME`).
pub const DRM_DIR_NAME: &str = "/dev/dri";

/// Default DRM primary node prefix (`DRM_PRIMARY_MINOR_NAME`).
pub const DRM_PRIMARY_MINOR_NAME: &str = "card";

/// Default DRM device path (`/dev/dri/card0`).
pub const DEFAULT_DRM_DEVICE: &str = "/dev/dri/card0";

/// Linux DRM client capability constant for universal planes (`DRM_CLIENT_CAP_UNIVERSAL_PLANES`).
pub const DRM_CLIENT_CAP_UNIVERSAL_PLANES: u64 = 2;

/// Default framebuffer color depth passed to `drmModeAddFB`.
pub const KMS_FB_DEPTH: u8 = 24;

/// Default framebuffer bits-per-pixel passed to dumb-buffer creation and `drmModeAddFB`.
pub const KMS_FB_BPP: u8 = 32;

/// Module capability string (`set_capability("vout window", 9)`).
pub const KMS_MODULE_CAPABILITY: &str = "vout window";

/// Module capability priority score.
pub const KMS_MODULE_SCORE: i32 = 9;

/// Module short name (`set_shortname("kms")`).
pub const KMS_MODULE_SHORTNAME: &str = "kms";

/// Module description (`set_description(...)`).
pub const KMS_MODULE_DESCRIPTION: &str = "Linux kernel mode setting window provider";

/// Module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const KMS_MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";

/// Obsolete option name retained since VLC 4.0.0 (`add_obsolete_string("kms")`).
pub const KMS_OBSOLETE_VAR: &str = "kms";

/// DRM connector type indices matching `<drm/drm_mode.h>` (`DRM_MODE_CONNECTOR_*`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DrmConnectorType {
    Unknown = 0,
    Vga = 1,
    DviI = 2,
    DviD = 3,
    DviA = 4,
    Composite = 5,
    SVideo = 6,
    Lvds = 7,
    Component = 8,
    NinePinDin = 9,
    DisplayPort = 10,
    HdmiA = 11,
    HdmiB = 12,
    Tv = 13,
    Edp = 14,
    Virtual = 15,
    Dsi = 16,
    Dpi = 17,
    Writeback = 18,
    Spi = 19,
    Usb = 20,
}

/// Ordered table of DRM connector type names (`connector_type_names[]` in `kms.c`).
pub const CONNECTOR_TYPE_NAMES: &[&str] = &[
    "Unknown",   // 0: DRM_MODE_CONNECTOR_Unknown
    "VGA",       // 1: DRM_MODE_CONNECTOR_VGA
    "DVI-I",     // 2: DRM_MODE_CONNECTOR_DVII
    "DVI-D",     // 3: DRM_MODE_CONNECTOR_DVID
    "DVI-A",     // 4: DRM_MODE_CONNECTOR_DVIA
    "Composite", // 5: DRM_MODE_CONNECTOR_Composite
    "SVIDEO",    // 6: DRM_MODE_CONNECTOR_SVIDEO
    "LVDS",      // 7: DRM_MODE_CONNECTOR_LVDS
    "Component", // 8: DRM_MODE_CONNECTOR_Component
    "DIN",       // 9: DRM_MODE_CONNECTOR_9PinDIN
    "DP",        // 10: DRM_MODE_CONNECTOR_DisplayPort
    "HDMI-A",    // 11: DRM_MODE_CONNECTOR_HDMIA
    "HDMI-B",    // 12: DRM_MODE_CONNECTOR_HDMIB
    "TV",        // 13: DRM_MODE_CONNECTOR_TV
    "eDP",       // 14: DRM_MODE_CONNECTOR_eDP
    "Virtual",   // 15: DRM_MODE_CONNECTOR_VIRTUAL
    "DSI",       // 16: DRM_MODE_CONNECTOR_DSI
    "DPI",       // 17: DRM_MODE_CONNECTOR_DPI
    "Writeback", // 18: DRM_MODE_CONNECTOR_WRITEBACK
    "SPI",       // 19: DRM_MODE_CONNECTOR_SPI
    "USB",       // 20: DRM_MODE_CONNECTOR_USB
];

/// Returns the human-readable DRM connector type string for `connector_type`.
pub fn connector_type_name(connector_type: u32) -> Option<&'static str> {
    CONNECTOR_TYPE_NAMES.get(connector_type as usize).copied()
}

/// Formats a DRM connector name as `<conn>-<i>` matching `kms.c` (`snprintf(name, ..., "%s-%d", ...)`).
pub fn format_connector_name(connector_type: u32, connector_type_id: u32) -> Option<String> {
    connector_type_name(connector_type).map(|ty| format!("{ty}-{connector_type_id}"))
}

/// Return status for internal device/CRTC discovery (`deviceRval` in `kms.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DeviceRval {
    DrvSuccess,
    DrvTryNext,
    DrvFail,
}

/// DRM connector link status (`drmModeConnection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DrmConnection {
    Connected,
    #[default]
    Disconnected,
    UnknownConnection,
}

/// Window provider type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Kms,
}

/// Display mode descriptor (`drmModeModeInfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmModeInfo {
    pub clock: u32,
    pub hdisplay: u32,
    pub vdisplay: u32,
    pub vrefresh: u32,
    pub flags: u32,
    pub mode_type: u32,
    pub name: String,
}

/// DRM encoder descriptor (`drmModeEncoder`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmModeEncoder {
    pub encoder_id: u32,
    pub encoder_type: u32,
    pub crtc_id: u32,
    pub possible_crtcs: u32,
    pub possible_clones: u32,
}

/// DRM connector descriptor (`drmModeConnector`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmModeConnector {
    pub connector_id: u32,
    pub encoder_id: u32,
    pub connector_type: u32,
    pub connector_type_id: u32,
    pub connection: DrmConnection,
    pub modes: Vec<DrmModeInfo>,
    pub encoders: Vec<u32>,
}

/// Saved or active CRTC configuration (`drmModeCrtc`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmModeCrtc {
    pub crtc_id: u32,
    pub buffer_id: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub mode_valid: bool,
    pub mode: DrmModeInfo,
}

/// DRM mode resources (`drmModeRes`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmModeRes {
    pub crtcs: Vec<u32>,
    pub connectors: Vec<u32>,
    pub encoders: Vec<u32>,
    pub fbs: Vec<u32>,
}

/// DRM driver version information (`drmVersion`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DrmVersion {
    pub version_major: i32,
    pub version_minor: i32,
    pub version_patchlevel: i32,
    pub name: String,
    pub date: Option<String>,
    pub desc: Option<String>,
}

/// Dumb buffer allocation response (`struct drm_mode_create_dumb`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DrmDumbBuffer {
    pub width: u32,
    pub height: u32,
    pub bpp: u32,
    pub handle: u32,
    pub pitch: u32,
    pub size: u64,
}

/// Window configuration passed to `WindowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
}

/// Diagnostic log level matching VLC's `msg_*` macros.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Dbg,
    Info,
    Warn,
    Err,
}

/// Captured diagnostic message from KMS window operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogMessage {
    pub level: LogLevel,
    pub text: String,
}

/// Safe pure-Rust abstraction over the libdrm/KMS kernel ioctl interface.
pub trait DrmBackend {
    /// Opens a DRM device node (mirrors `vlc_open(psz_device, O_RDWR)`).
    fn open_device(&mut self, path: &str) -> VlcResult<i32>;

    /// Closes an open DRM file descriptor (mirrors `vlc_close`).
    fn close_device(&mut self, fd: i32) -> VlcResult<()>;

    /// Queries the DRM driver version (`drmGetVersion`).
    fn get_version(&self, fd: i32) -> VlcResult<DrmVersion>;

    /// Sets a DRM client capability (`drmSetClientCap`).
    fn set_client_cap(&mut self, fd: i32, cap: u64, value: u64) -> VlcResult<()>;

    /// Drops DRM master privileges (`drmDropMaster`).
    fn drop_master(&mut self, fd: i32) -> VlcResult<()>;

    /// Queries mode resources (`drmModeGetResources`).
    fn get_resources(&self, fd: i32) -> VlcResult<DrmModeRes>;

    /// Fetches connector metadata (`drmModeGetConnector`).
    fn get_connector(&self, fd: i32, connector_id: u32) -> Option<DrmModeConnector>;

    /// Fetches encoder metadata (`drmModeGetEncoder`).
    fn get_encoder(&self, fd: i32, encoder_id: u32) -> Option<DrmModeEncoder>;

    /// Fetches CRTC state (`drmModeGetCrtc`).
    fn get_crtc(&self, fd: i32, crtc_id: u32) -> Option<DrmModeCrtc>;

    /// Allocates a dumb buffer (`DRM_IOCTL_MODE_CREATE_DUMB`).
    fn create_dumb_buffer(
        &mut self,
        fd: i32,
        width: u32,
        height: u32,
        bpp: u32,
    ) -> VlcResult<DrmDumbBuffer>;

    /// Destroys a dumb buffer (`DRM_IOCTL_MODE_DESTROY_DUMB`).
    fn destroy_dumb_buffer(&mut self, fd: i32, handle: u32) -> VlcResult<()>;

    /// Registers a framebuffer object for a dumb buffer (`drmModeAddFB`).
    #[allow(clippy::too_many_arguments)]
    fn add_fb(
        &mut self,
        fd: i32,
        width: u32,
        height: u32,
        depth: u8,
        bpp: u8,
        pitch: u32,
        bo_handle: u32,
    ) -> VlcResult<u32>;

    /// Removes a framebuffer object (`drmModeRmFB`).
    fn rm_fb(&mut self, fd: i32, fb_id: u32) -> VlcResult<()>;

    /// Applies a CRTC mode and framebuffer (`drmModeSetCrtc`).
    #[allow(clippy::too_many_arguments)]
    fn set_crtc(
        &mut self,
        fd: i32,
        crtc_id: u32,
        fb_id: u32,
        x: u32,
        y: u32,
        connectors: &[u32],
        mode: Option<&DrmModeInfo>,
    ) -> VlcResult<()>;
}

/// Private KMS window state (`struct vout_window_sys_t` in `kms.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutWindowSys {
    pub crtc: u32,
    pub drm_fd: i32,
    pub width: u32,
    pub height: u32,
    pub mode_res: Option<DrmModeRes>,
    pub mode: Option<DrmModeInfo>,
    pub conn: Option<DrmModeConnector>,
    pub connector: u32,
    pub saved_crtc: Option<DrmModeCrtc>,
    pub framebuffer: u32,
    pub main_buffer: u32,
}

/// Reported output device entry from `vlc_window_ReportOutputDevice`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ReportedOutputDevice {
    pub id: String,
    pub name: String,
}

/// Pure-Rust representation of `vlc_window_t` state needed by `kms.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: Option<VlcWindowType>,
    pub display_drm_fd: Option<i32>,
    pub handle_crtc: u32,
    pub kms_device: Option<String>,
    pub kms_connector: Option<String>,
    pub reported_outputs: Vec<ReportedOutputDevice>,
    pub reported_size: Option<(u32, u32)>,
    pub logs: Vec<LogMessage>,
    pub sys: Option<VoutWindowSys>,
    pub is_enabled: bool,
}

impl VlcWindow {
    /// Creates a new uninitialized window handle with optional `kms-device` and `kms-connector`.
    pub fn new(kms_device: Option<impl Into<String>>, kms_connector: Option<impl Into<String>>) -> Self {
        Self {
            kms_device: kms_device.map(Into::into),
            kms_connector: kms_connector.map(Into::into),
            ..Self::default()
        }
    }

    fn log(&mut self, level: LogLevel, text: impl Into<String>) {
        self.logs.push(LogMessage {
            level,
            text: text.into(),
        });
    }

    fn report_output_device(&mut self, id: String, name: String) {
        self.reported_outputs.push(ReportedOutputDevice { id, name });
    }

    fn report_size(&mut self, width: u32, height: u32) {
        self.reported_size = Some((width, height));
    }

    fn inherit_kms_device(&self) -> Option<&str> {
        self.kms_device.as_deref().filter(|s| !s.is_empty())
    }

    fn inherit_kms_connector(&self) -> Option<&str> {
        self.kms_connector.as_deref().filter(|s| !s.is_empty())
    }
}

/// Finds a compatible CRTC for `conn` (`FindCRTC` in `kms.c`).
pub fn find_crtc<B: DrmBackend>(
    wnd: &mut VlcWindow,
    backend: &B,
    res: &DrmModeRes,
    conn: &DrmModeConnector,
) -> DeviceRval {
    let drm_fd = match wnd.sys.as_ref() {
        Some(sys) => sys.drm_fd,
        None => return DeviceRval::DrvFail,
    };

    // Try current encoder and CRTC combo.
    if conn.encoder_id != 0 {
        if let Some(enc) = backend.get_encoder(drm_fd, conn.encoder_id) {
            if enc.crtc_id != 0 {
                wnd.log(
                    LogLevel::Dbg,
                    format!("Got CRTC {} from current encoder", enc.crtc_id),
                );
                if let Some(sys) = wnd.sys.as_mut() {
                    sys.crtc = enc.crtc_id;
                }
                return DeviceRval::DrvSuccess;
            }
        }
    }

    // Iterate all available encoders to find CRTC.
    for &enc_id in &conn.encoders {
        let Some(enc) = backend.get_encoder(drm_fd, enc_id) else {
            continue;
        };
        for (j, &crtc_id) in res.crtcs.iter().enumerate() {
            let Some(mask) = (j as u32).checked_lt_mask() else {
                break;
            };
            if (enc.possible_crtcs & mask) != 0 && crtc_id != 0 {
                if let Some(sys) = wnd.sys.as_mut() {
                    sys.crtc = crtc_id;
                }
                return DeviceRval::DrvSuccess;
            }
        }
    }

    wnd.log(
        LogLevel::Err,
        format!("Cannot find CRTC for connector {}", conn.connector_id),
    );
    DeviceRval::DrvTryNext
}

trait BitIndexMask {
    fn checked_lt_mask(self) -> Option<u32>;
}

impl BitIndexMask for u32 {
    fn checked_lt_mask(self) -> Option<u32> {
        if self < 32 { Some(1u32 << self) } else { None }
    }
}

/// Validates connector connection/modes and selects its resolution and CRTC (`SetupDevice`).
pub fn setup_device<B: DrmBackend>(
    wnd: &mut VlcWindow,
    backend: &B,
    res: &DrmModeRes,
    conn: &DrmModeConnector,
) -> DeviceRval {
    if conn.connection != DrmConnection::Connected || conn.modes.is_empty() {
        return DeviceRval::DrvTryNext;
    }

    let first_mode = conn.modes[0].clone();
    let width = first_mode.hdisplay;
    let height = first_mode.vdisplay;

    if let Some(sys) = wnd.sys.as_mut() {
        sys.width = width;
        sys.height = height;
        sys.mode = Some(first_mode);
    } else {
        return DeviceRval::DrvFail;
    }

    wnd.log(
        LogLevel::Dbg,
        format!(
            "Mode resolution for connector {} is {}x{}",
            conn.connector_id, width, height
        ),
    );

    let ret = find_crtc(wnd, backend, res, conn);
    if ret != DeviceRval::DrvSuccess {
        wnd.log(
            LogLevel::Dbg,
            format!("No valid CRTC for connector {}", conn.connector_id),
        );
        return ret;
    }

    DeviceRval::DrvSuccess
}

/// Enumerates connected DRM outputs and reports output devices (`UpdateOutputs`).
pub fn update_outputs<B: DrmBackend>(wnd: &mut VlcWindow, backend: &B) {
    let (drm_fd, mode_res, initial_crtc) = match wnd.sys.as_ref() {
        Some(sys) => match sys.mode_res.as_ref() {
            Some(res) => (sys.drm_fd, res.clone(), sys.crtc),
            None => return,
        },
        None => return,
    };

    wnd.log(LogLevel::Info, "Updating list of connectors:");
    if initial_crtc != 0 {
        return;
    }

    for &conn_id in &mode_res.connectors {
        let current_crtc = wnd.sys.as_ref().map(|s| s.crtc).unwrap_or(0);
        if current_crtc != 0 {
            break;
        }

        let Some(conn) = backend.get_connector(drm_fd, conn_id) else {
            continue;
        };

        if conn.connection != DrmConnection::Connected {
            continue;
        }

        let Some(name) = format_connector_name(conn.connector_type, conn.connector_type_id) else {
            continue;
        };

        // Iterate all available encoders to find matching CRTC bitmask.
        for &enc_id in &conn.encoders {
            let Some(enc) = backend.get_encoder(drm_fd, enc_id) else {
                continue;
            };
            if let Some(mask) = current_crtc.checked_lt_mask() {
                if (enc.possible_crtcs & mask) != 0 {
                    wnd.report_output_device(name.clone(), name);
                    break;
                }
            }
        }
    }
}

/// Enables the KMS window, allocates a dumb framebuffer, and modesets the CRTC (`WindowEnable`).
pub fn window_enable<B: DrmBackend>(
    wnd: &mut VlcWindow,
    backend: &mut B,
    _cfg: Option<&VlcWindowCfg>,
) -> VlcResult<()> {
    let (drm_fd, mode_res) = match wnd.sys.as_ref() {
        Some(sys) => match sys.mode_res.as_ref() {
            Some(res) => (sys.drm_fd, res.clone()),
            None => return Err(VlcError::Generic("missing DRM mode resources".to_string())),
        },
        None => return Err(VlcError::NoObj),
    };

    let connector_request = wnd.inherit_kms_connector().map(ToOwned::to_owned);
    let mut found_connector = false;

    wnd.log(
        LogLevel::Info,
        format!("Looping over {} resources", mode_res.connectors.len()),
    );

    for (c, &conn_id) in mode_res.connectors.iter().enumerate() {
        if wnd.sys.as_ref().map(|s| s.crtc).unwrap_or(0) != 0 {
            break;
        }

        let Some(conn) = backend.get_connector(drm_fd, conn_id) else {
            continue;
        };

        let Some(name) = format_connector_name(conn.connector_type, conn.connector_type_id) else {
            continue;
        };

        if let Some(ref req) = connector_request {
            if &name != req {
                wnd.log(LogLevel::Info, format!("connector {name} skipped"));
                continue;
            }
        }

        wnd.log(LogLevel::Info, format!("connector {c}: {name}"));
        found_connector = true;

        let ret = setup_device(wnd, backend, &mode_res, &conn);
        if ret != DeviceRval::DrvSuccess {
            if ret != DeviceRval::DrvTryNext {
                wnd.log(
                    LogLevel::Err,
                    format!("Cannot do setup for connector {name} {c}:{conn_id}"),
                );
                if let Some(sys) = wnd.sys.as_mut() {
                    sys.mode_res = None;
                }
                return Err(VlcError::Generic(format!(
                    "Cannot do setup for connector {name}"
                )));
            }
            found_connector = false;
            wnd.log(
                LogLevel::Dbg,
                format!(" - Connector {c}: could not setup device"),
            );
            continue;
        }

        if let Some(sys) = wnd.sys.as_mut() {
            sys.connector = conn.connector_id;
            sys.conn = Some(conn);
        }
        break;
    }

    if !found_connector {
        wnd.log(LogLevel::Warn, "Could not find a valid connector");
        return Err(VlcError::NotFound(
            "Could not find a valid connector".to_string(),
        ));
    }

    let (crtc, width, height, connector, mode) = match wnd.sys.as_ref() {
        Some(sys) => (sys.crtc, sys.width, sys.height, sys.connector, sys.mode.clone()),
        None => return Err(VlcError::NoObj),
    };

    wnd.handle_crtc = crtc;
    let saved_crtc = backend.get_crtc(drm_fd, crtc);
    if let Some(sys) = wnd.sys.as_mut() {
        sys.saved_crtc = saved_crtc;
    }

    let dumb = match backend.create_dumb_buffer(drm_fd, width, height, KMS_FB_BPP as u32) {
        Ok(b) => b,
        Err(err) => {
            cleanup_enable_failure(wnd);
            return Err(err);
        }
    };

    let new_fb = match backend.add_fb(
        drm_fd,
        width,
        height,
        KMS_FB_DEPTH,
        KMS_FB_BPP,
        dumb.pitch,
        dumb.handle,
    ) {
        Ok(fb) => fb,
        Err(err) => {
            let _ = backend.destroy_dumb_buffer(drm_fd, dumb.handle);
            cleanup_enable_failure(wnd);
            return Err(err);
        }
    };

    if let Err(err) = backend.set_crtc(
        drm_fd,
        crtc,
        new_fb,
        0,
        0,
        &[connector],
        mode.as_ref(),
    ) {
        let _ = backend.rm_fb(drm_fd, new_fb);
        let _ = backend.destroy_dumb_buffer(drm_fd, dumb.handle);
        cleanup_enable_failure(wnd);
        return Err(err);
    }

    if let Some(sys) = wnd.sys.as_mut() {
        sys.framebuffer = new_fb;
        sys.main_buffer = dumb.handle;
    }
    wnd.is_enabled = true;
    wnd.report_size(width, height);

    Ok(())
}

fn cleanup_enable_failure(wnd: &mut VlcWindow) {
    if let Some(sys) = wnd.sys.as_mut() {
        sys.saved_crtc = None;
        sys.conn = None;
        sys.crtc = 0;
    }
}

/// Disables the KMS window, restoring the saved CRTC state and freeing the dumb buffer (`WindowDisable`).
pub fn window_disable<B: DrmBackend>(wnd: &mut VlcWindow, backend: &mut B) -> VlcResult<()> {
    let sys = wnd.sys.as_mut().ok_or(VlcError::NoObj)?;
    sys.crtc = 0;

    let drm_fd = sys.drm_fd;
    let connector = sys.connector;
    let fb_id = sys.framebuffer;
    let main_buffer = sys.main_buffer;

    if let Some(saved) = sys.saved_crtc.take() {
        backend.set_crtc(
            drm_fd,
            saved.crtc_id,
            saved.buffer_id,
            saved.x,
            saved.y,
            &[connector],
            Some(&saved.mode),
        )?;
    }

    sys.conn = None;
    sys.framebuffer = 0;
    sys.main_buffer = 0;
    wnd.is_enabled = false;
    wnd.handle_crtc = 0;

    if fb_id != 0 {
        backend.rm_fb(drm_fd, fb_id)?;
    }
    if main_buffer != 0 {
        backend.destroy_dumb_buffer(drm_fd, main_buffer)?;
    }

    Ok(())
}

/// Closes the KMS window, releasing DRM resources, dropping master, and closing `drm_fd` (`WindowClose`).
pub fn window_close<B: DrmBackend>(wnd: &mut VlcWindow, backend: &mut B) -> VlcResult<()> {
    let Some(mut sys) = wnd.sys.take() else {
        return Ok(());
    };

    sys.mode_res = None;
    let _ = backend.set_client_cap(sys.drm_fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 0);
    let _ = backend.drop_master(sys.drm_fd);
    let close_res = backend.close_device(sys.drm_fd);
    wnd.display_drm_fd = None;
    wnd.handle_crtc = 0;
    wnd.is_enabled = false;
    close_res
}

/// Opens and initializes a KMS `vout window` provider (`OpenWindow` in `kms.c`).
pub fn open_window<B: DrmBackend>(wnd: &mut VlcWindow, backend: &mut B) -> VlcResult<()> {
    let Some(device_path) = wnd.inherit_kms_device().map(ToOwned::to_owned) else {
        wnd.log(LogLevel::Err, "Don't know which DRM device to open");
        return Err(VlcError::Generic(
            "Don't know which DRM device to open".to_string(),
        ));
    };

    let drm_fd = match backend.open_device(&device_path) {
        Ok(fd) if fd >= 0 => fd,
        Ok(_) | Err(_) => {
            wnd.log(LogLevel::Err, format!("cannot open {device_path}"));
            return Err(VlcError::Io(format!("cannot open {device_path}")));
        }
    };

    match backend.get_version(drm_fd) {
        Ok(version) => {
            let date = version.date.as_deref().unwrap_or("unknown");
            let desc = version.desc.as_deref().unwrap_or("unknown");
            wnd.log(
                LogLevel::Dbg,
                format!(
                    "Using DRM driver {} version {}.{}.{} (build {}): {}",
                    version.name,
                    version.version_major,
                    version.version_minor,
                    version.version_patchlevel,
                    date,
                    desc
                ),
            );
        }
        Err(_) => {
            wnd.log(
                LogLevel::Err,
                format!("device {device_path} doesn't support DRM"),
            );
            let _ = backend.drop_master(drm_fd);
            let _ = backend.close_device(drm_fd);
            return Err(VlcError::Unsupported(format!(
                "device {device_path} doesn't support DRM"
            )));
        }
    }

    let _ = backend.set_client_cap(drm_fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 1);

    let mode_res = match backend.get_resources(drm_fd) {
        Ok(res) => res,
        Err(_) => {
            wnd.log(LogLevel::Err, "Didn't get DRM resources");
            let _ = backend.set_client_cap(drm_fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 0);
            let _ = backend.drop_master(drm_fd);
            let _ = backend.close_device(drm_fd);
            return Err(VlcError::Generic("Didn't get DRM resources".to_string()));
        }
    };

    wnd.sys = Some(VoutWindowSys {
        drm_fd,
        mode_res: Some(mode_res),
        ..VoutWindowSys::default()
    });
    wnd.window_type = Some(VlcWindowType::Kms);
    wnd.display_drm_fd = Some(drm_fd);

    update_outputs(wnd, backend);
    Ok(())
}

/// Static module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KmsModuleDescriptor {
    pub shortname: &'static str,
    pub subcategory: &'static str,
    pub obsolete_var: &'static str,
    pub device_var: &'static str,
    pub default_device: &'static str,
    pub connector_var: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

impl Default for KmsModuleDescriptor {
    fn default() -> Self {
        Self {
            shortname: KMS_MODULE_SHORTNAME,
            subcategory: KMS_MODULE_SUBCATEGORY,
            obsolete_var: KMS_OBSOLETE_VAR,
            device_var: KMS_DEVICE_VAR,
            default_device: DEFAULT_DRM_DEVICE,
            connector_var: KMS_CONNECTOR_VAR,
            description: KMS_MODULE_DESCRIPTION,
            capability: KMS_MODULE_CAPABILITY,
            score: KMS_MODULE_SCORE,
        }
    }
}

/// Self-contained in-memory virtual DRM backend for deterministic testing and simulation.
#[derive(Debug, Clone, Default)]
pub struct VirtualDrmBackend {
    pub devices: HashMap<String, VirtualDrmDevice>,
    open_fds: HashMap<i32, String>,
    next_fd: i32,
    next_handle: u32,
    next_fb: u32,
    pub fail_create_dumb: bool,
    pub fail_add_fb: bool,
    pub fail_set_crtc: bool,
}

/// Simulated DRM device state inside `VirtualDrmBackend`.
#[derive(Debug, Clone)]
pub struct VirtualDrmDevice {
    pub version: Option<DrmVersion>,
    pub resources: Option<DrmModeRes>,
    pub connectors: HashMap<u32, DrmModeConnector>,
    pub encoders: HashMap<u32, DrmModeEncoder>,
    pub crtcs: HashMap<u32, DrmModeCrtc>,
    pub client_caps: HashMap<u64, u64>,
    pub dumb_buffers: HashMap<u32, DrmDumbBuffer>,
    pub framebuffers: HashMap<u32, (u32, u32, u32)>,
    pub is_master: bool,
}

impl Default for VirtualDrmDevice {
    fn default() -> Self {
        Self {
            version: None,
            resources: None,
            connectors: HashMap::new(),
            encoders: HashMap::new(),
            crtcs: HashMap::new(),
            client_caps: HashMap::new(),
            dumb_buffers: HashMap::new(),
            framebuffers: HashMap::new(),
            is_master: false,
        }
    }
}

impl VirtualDrmBackend {
    pub fn new() -> Self {
        Self {
            next_fd: 3,
            next_handle: 1,
            next_fb: 100,
            ..Self::default()
        }
    }

    pub fn add_device(&mut self, path: impl Into<String>, dev: VirtualDrmDevice) {
        self.devices.insert(path.into(), dev);
    }

    fn device_by_fd(&self, fd: i32) -> VlcResult<&VirtualDrmDevice> {
        let path = self
            .open_fds
            .get(&fd)
            .ok_or_else(|| VlcError::Io(format!("invalid drm fd {fd}")))?;
        self.devices
            .get(path)
            .ok_or_else(|| VlcError::NotFound(format!("drm device {path} removed")))
    }

    fn device_by_fd_mut(&mut self, fd: i32) -> VlcResult<&mut VirtualDrmDevice> {
        let path = self
            .open_fds
            .get(&fd)
            .cloned()
            .ok_or_else(|| VlcError::Io(format!("invalid drm fd {fd}")))?;
        self.devices
            .get_mut(&path)
            .ok_or_else(|| VlcError::NotFound(format!("drm device {path} removed")))
    }
}

impl fmt::Display for DeviceRval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DrvSuccess => write!(f, "drvSuccess"),
            Self::DrvTryNext => write!(f, "drvTryNext"),
            Self::DrvFail => write!(f, "drvFail"),
        }
    }
}

impl DrmBackend for VirtualDrmBackend {
    fn open_device(&mut self, path: &str) -> VlcResult<i32> {
        let dev = self
            .devices
            .get_mut(path)
            .ok_or_else(|| VlcError::Io(format!("no such device: {path}")))?;
        dev.is_master = true;
        let fd = self.next_fd;
        self.next_fd += 1;
        self.open_fds.insert(fd, path.to_string());
        Ok(fd)
    }

    fn close_device(&mut self, fd: i32) -> VlcResult<()> {
        self.open_fds
            .remove(&fd)
            .map(|_| ())
            .ok_or_else(|| VlcError::Io(format!("invalid drm fd {fd}")))
    }

    fn get_version(&self, fd: i32) -> VlcResult<DrmVersion> {
        let dev = self.device_by_fd(fd)?;
        dev.version
            .clone()
            .ok_or_else(|| VlcError::Unsupported("device does not support DRM".to_string()))
    }

    fn set_client_cap(&mut self, fd: i32, cap: u64, value: u64) -> VlcResult<()> {
        let dev = self.device_by_fd_mut(fd)?;
        dev.client_caps.insert(cap, value);
        Ok(())
    }

    fn drop_master(&mut self, fd: i32) -> VlcResult<()> {
        let dev = self.device_by_fd_mut(fd)?;
        dev.is_master = false;
        Ok(())
    }

    fn get_resources(&self, fd: i32) -> VlcResult<DrmModeRes> {
        let dev = self.device_by_fd(fd)?;
        dev.resources
            .clone()
            .ok_or_else(|| VlcError::Generic("no DRM mode resources".to_string()))
    }

    fn get_connector(&self, fd: i32, connector_id: u32) -> Option<DrmModeConnector> {
        self.device_by_fd(fd)
            .ok()
            .and_then(|d| d.connectors.get(&connector_id).cloned())
    }

    fn get_encoder(&self, fd: i32, encoder_id: u32) -> Option<DrmModeEncoder> {
        self.device_by_fd(fd)
            .ok()
            .and_then(|d| d.encoders.get(&encoder_id).cloned())
    }

    fn get_crtc(&self, fd: i32, crtc_id: u32) -> Option<DrmModeCrtc> {
        self.device_by_fd(fd)
            .ok()
            .and_then(|d| d.crtcs.get(&crtc_id).cloned())
    }

    fn create_dumb_buffer(
        &mut self,
        fd: i32,
        width: u32,
        height: u32,
        bpp: u32,
    ) -> VlcResult<DrmDumbBuffer> {
        if self.fail_create_dumb {
            return Err(VlcError::Io("simulated create_dumb failure".to_string()));
        }
        let handle = self.next_handle;
        self.next_handle += 1;
        let pitch = width.saturating_mul(bpp.div_ceil(8));
        let size = u64::from(pitch).saturating_mul(u64::from(height));
        let buf = DrmDumbBuffer {
            width,
            height,
            bpp,
            handle,
            pitch,
            size,
        };
        let dev = self.device_by_fd_mut(fd)?;
        dev.dumb_buffers.insert(handle, buf);
        Ok(buf)
    }

    fn destroy_dumb_buffer(&mut self, fd: i32, handle: u32) -> VlcResult<()> {
        let dev = self.device_by_fd_mut(fd)?;
        dev.dumb_buffers
            .remove(&handle)
            .map(|_| ())
            .ok_or_else(|| VlcError::NotFound(format!("dumb handle {handle} not found")))
    }

    fn add_fb(
        &mut self,
        fd: i32,
        width: u32,
        height: u32,
        _depth: u8,
        _bpp: u8,
        _pitch: u32,
        bo_handle: u32,
    ) -> VlcResult<u32> {
        if self.fail_add_fb {
            return Err(VlcError::Io("simulated add_fb failure".to_string()));
        }
        let fb_id = self.next_fb;
        self.next_fb += 1;
        let dev = self.device_by_fd_mut(fd)?;
        if !dev.dumb_buffers.contains_key(&bo_handle) {
            return Err(VlcError::InvalidArg("unknown dumb buffer handle".to_string()));
        }
        dev.framebuffers.insert(fb_id, (width, height, bo_handle));
        Ok(fb_id)
    }

    fn rm_fb(&mut self, fd: i32, fb_id: u32) -> VlcResult<()> {
        let dev = self.device_by_fd_mut(fd)?;
        dev.framebuffers
            .remove(&fb_id)
            .map(|_| ())
            .ok_or_else(|| VlcError::NotFound(format!("fb {fb_id} not found")))
    }

    fn set_crtc(
        &mut self,
        fd: i32,
        crtc_id: u32,
        fb_id: u32,
        x: u32,
        y: u32,
        _connectors: &[u32],
        mode: Option<&DrmModeInfo>,
    ) -> VlcResult<()> {
        if self.fail_set_crtc {
            return Err(VlcError::Io("simulated set_crtc failure".to_string()));
        }
        let dev = self.device_by_fd_mut(fd)?;
        let crtc = dev
            .crtcs
            .get_mut(&crtc_id)
            .ok_or_else(|| VlcError::NotFound(format!("crtc {crtc_id} not found")))?;
        crtc.buffer_id = fb_id;
        crtc.x = x;
        crtc.y = y;
        if let Some(m) = mode {
            crtc.width = m.hdisplay;
            crtc.height = m.vdisplay;
            crtc.mode = m.clone();
            crtc.mode_valid = true;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> VirtualDrmBackend {
        let mut dev = VirtualDrmDevice {
            version: Some(DrmVersion {
                version_major: 1,
                version_minor: 6,
                version_patchlevel: 0,
                name: "i915".to_string(),
                date: Some("20201103".to_string()),
                desc: Some("Intel Graphics".to_string()),
            }),
            resources: Some(DrmModeRes {
                crtcs: vec![31, 42],
                connectors: vec![10, 11],
                encoders: vec![20, 21],
                fbs: vec![],
            }),
            ..VirtualDrmDevice::default()
        };

        dev.crtcs.insert(
            31,
            DrmModeCrtc {
                crtc_id: 31,
                buffer_id: 7,
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
                mode_valid: true,
                mode: DrmModeInfo {
                    hdisplay: 1280,
                    vdisplay: 720,
                    vrefresh: 60,
                    name: "1280x720".to_string(),
                    ..DrmModeInfo::default()
                },
            },
        );
        dev.crtcs.insert(
            42,
            DrmModeCrtc {
                crtc_id: 42,
                buffer_id: 9,
                x: 10,
                y: 20,
                width: 1920,
                height: 1080,
                mode_valid: true,
                mode: DrmModeInfo {
                    hdisplay: 1920,
                    vdisplay: 1080,
                    vrefresh: 60,
                    name: "1920x1080".to_string(),
                    ..DrmModeInfo::default()
                },
            },
        );

        dev.encoders.insert(
            20,
            DrmModeEncoder {
                encoder_id: 20,
                crtc_id: 31,
                possible_crtcs: 0b01,
                ..DrmModeEncoder::default()
            },
        );
        dev.encoders.insert(
            21,
            DrmModeEncoder {
                encoder_id: 21,
                crtc_id: 0,
                possible_crtcs: 0b10,
                ..DrmModeEncoder::default()
            },
        );

        dev.connectors.insert(
            10,
            DrmModeConnector {
                connector_id: 10,
                encoder_id: 20,
                connector_type: DrmConnectorType::Edp as u32,
                connector_type_id: 1,
                connection: DrmConnection::Connected,
                modes: vec![DrmModeInfo {
                    hdisplay: 1920,
                    vdisplay: 1200,
                    vrefresh: 60,
                    name: "1920x1200".to_string(),
                    ..DrmModeInfo::default()
                }],
                encoders: vec![20],
            },
        );
        dev.connectors.insert(
            11,
            DrmModeConnector {
                connector_id: 11,
                encoder_id: 0,
                connector_type: DrmConnectorType::HdmiA as u32,
                connector_type_id: 2,
                connection: DrmConnection::Connected,
                modes: vec![DrmModeInfo {
                    hdisplay: 3840,
                    vdisplay: 2160,
                    vrefresh: 60,
                    name: "3840x2160".to_string(),
                    ..DrmModeInfo::default()
                }],
                encoders: vec![21],
            },
        );

        let mut backend = VirtualDrmBackend::new();
        backend.add_device(DEFAULT_DRM_DEVICE, dev);
        backend
    }

    #[test]
    fn connector_names_match_upstream_table() {
        assert_eq!(connector_type_name(0), Some("Unknown"));
        assert_eq!(connector_type_name(10), Some("DP"));
        assert_eq!(connector_type_name(11), Some("HDMI-A"));
        assert_eq!(connector_type_name(20), Some("USB"));
        assert_eq!(connector_type_name(21), None);
        assert_eq!(format_connector_name(11, 2).as_deref(), Some("HDMI-A-2"));
        assert_eq!(format_connector_name(14, 1).as_deref(), Some("eDP-1"));
        assert_eq!(KmsModuleDescriptor::default().score, 9);
    }

    #[test]
    fn open_enable_disable_close_restores_crtc_and_frees_buffers() {
        let mut backend = sample_backend();
        let mut wnd = VlcWindow::new(Some(DEFAULT_DRM_DEVICE), Some("HDMI-A-2"));

        open_window(&mut wnd, &mut backend).expect("open_window");
        assert_eq!(wnd.window_type, Some(VlcWindowType::Kms));
        assert!(wnd.display_drm_fd.is_some());
        assert_eq!(
            wnd.reported_outputs,
            vec![ReportedOutputDevice {
                id: "eDP-1".to_string(),
                name: "eDP-1".to_string(),
            }]
        );

        window_enable(&mut wnd, &mut backend, None).expect("window_enable");
        assert!(wnd.is_enabled);
        assert_eq!(wnd.handle_crtc, 42);
        assert_eq!(wnd.reported_size, Some((3840, 2160)));

        let dev = backend.devices.get(DEFAULT_DRM_DEVICE).unwrap();
        assert_eq!(dev.dumb_buffers.len(), 1);
        assert_eq!(dev.framebuffers.len(), 1);
        assert_eq!(dev.crtcs.get(&42).unwrap().width, 3840);

        window_disable(&mut wnd, &mut backend).expect("window_disable");
        assert!(!wnd.is_enabled);
        assert_eq!(wnd.handle_crtc, 0);

        let dev = backend.devices.get(DEFAULT_DRM_DEVICE).unwrap();
        assert!(dev.dumb_buffers.is_empty());
        assert!(dev.framebuffers.is_empty());
        // Restored original CRTC state.
        let restored = dev.crtcs.get(&42).unwrap();
        assert_eq!(restored.buffer_id, 9);
        assert_eq!(restored.x, 10);
        assert_eq!(restored.y, 20);
        assert_eq!(restored.width, 1920);
        assert_eq!(restored.height, 1080);

        window_close(&mut wnd, &mut backend).expect("window_close");
        assert!(wnd.sys.is_none());
        assert!(wnd.display_drm_fd.is_none());
        assert!(!backend.devices.get(DEFAULT_DRM_DEVICE).unwrap().is_master);
    }

    #[test]
    fn enable_rolls_back_dumb_buffer_and_fb_on_set_crtc_error() {
        let mut backend = sample_backend();
        let mut wnd = VlcWindow::new(Some(DEFAULT_DRM_DEVICE), Option::<&str>::None);
        open_window(&mut wnd, &mut backend).expect("open_window");

        backend.fail_set_crtc = true;
        let err = window_enable(&mut wnd, &mut backend, None).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert!(!wnd.is_enabled);

        let dev = backend.devices.get(DEFAULT_DRM_DEVICE).unwrap();
        assert!(dev.dumb_buffers.is_empty());
        assert!(dev.framebuffers.is_empty());
        assert!(wnd.sys.as_ref().unwrap().saved_crtc.is_none());
        assert!(wnd.sys.as_ref().unwrap().conn.is_none());
    }

    #[test]
    fn open_rejects_missing_device_or_non_drm_device() {
        let mut backend = VirtualDrmBackend::new();
        backend.add_device("/dev/null", VirtualDrmDevice::default());

        let mut wnd_missing = VlcWindow::new(Option::<&str>::None, Option::<&str>::None);
        assert!(matches!(
            open_window(&mut wnd_missing, &mut backend),
            Err(VlcError::Generic(_))
        ));

        let mut wnd_non_drm = VlcWindow::new(Some("/dev/null"), Option::<&str>::None);
        assert!(matches!(
            open_window(&mut wnd_non_drm, &mut backend),
            Err(VlcError::Unsupported(_))
        ));
    }
}
