//! Pure-Rust port of `videolan/vlc` `modules/video_output/vulkan/platform_xcb.c`.
//!
//! Vulkan platform-specific support for X11/XCB windows (`vk_x11`), providing
//! XCB connection lifecycle management, `VK_KHR_xcb_surface` extension selection,
//! and Vulkan surface creation (`vkCreateXcbSurfaceKHR`).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/vulkan/platform_xcb.c` (Copyright (C) 2018 Niklas Haas)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Vulkan XCB surface extension name (`VK_KHR_XCB_SURFACE_EXTENSION_NAME`).
pub const VK_KHR_XCB_SURFACE_EXTENSION_NAME: &str = "VK_KHR_xcb_surface";

/// Vulkan structure type for `VkXcbSurfaceCreateInfoKHR`.
pub const VK_STRUCTURE_TYPE_XCB_SURFACE_CREATE_INFO_KHR: u32 = 1_000_005_000;

/// Vulkan instance procedure name used to create an XCB surface.
pub const VK_CREATE_XCB_SURFACE_KHR_PROC: &str = "vkCreateXcbSurfaceKHR";

/// Vulkan success result code (`VK_SUCCESS`).
pub const VK_SUCCESS: i32 = 0;

/// VLC module metadata matching `vlc_module_begin()` in `platform_xcb.c`.
pub const MODULE_SHORTNAME: &str = "Vulkan XCB";
pub const MODULE_DESCRIPTION: &str = "XCB/X11 platform support for Vulkan";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_CAPABILITY: &str = "vulkan platform";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SHORTCUT: &str = "vk_x11";

/// Descriptor capturing the VLC plugin declaration for `platform_xcb.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcVulkanPlatformModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Static VLC module descriptor for the Vulkan XCB platform plugin.
pub const VLC_VK_XCB_MODULE: VlcVulkanPlatformModuleDescriptor =
    VlcVulkanPlatformModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: MODULE_SUBCATEGORY,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortcut: MODULE_SHORTCUT,
    };

/// Window system type corresponding to `enum vlc_window_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcWindowType {
    /// X11 window identified by an `XID` (`VLC_WINDOW_TYPE_XID`).
    Xid,
    /// Wayland surface (`VLC_WINDOW_TYPE_WAYLAND`).
    Wayland,
    /// Win32 HWND (`VLC_WINDOW_TYPE_HWND`).
    Hwnd,
    /// Apple NSObject (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject,
    /// Android ANativeWindow (`VLC_WINDOW_TYPE_ANDROID_NATIVE`).
    AndroidNative,
    /// Any other window backend.
    Other,
}

/// Native window handle union (`vlc_window::handle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcWindowHandle {
    /// X11 XID (`handle.xid`).
    Xid(u32),
    /// Opaque non-X11 window handle.
    Opaque(u64),
    /// Unset handle.
    None,
}

/// Display connection configuration (`vlc_window::display`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcWindowDisplay {
    /// X11 display string (`display.x11`), e.g. `":0"` or `"localhost:10.0"`.
    pub x11: Option<String>,
}

/// Minimal safe representation of `struct vlc_window` needed by `platform_xcb.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display: VlcWindowDisplay,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    /// Constructs an X11/XID window descriptor.
    pub fn new_x11(xid: u32, display: Option<impl Into<String>>) -> Self {
        Self {
            window_type: VlcWindowType::Xid,
            display: VlcWindowDisplay {
                x11: display.map(Into::into),
            },
            handle: VlcWindowHandle::Xid(xid),
        }
    }
}

/// Parsed X11 `DISPLAY` specification (`[protocol/][host]:display[.screen]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11DisplaySpec {
    pub protocol: Option<String>,
    pub host: Option<String>,
    pub display: u32,
    pub screen: u32,
}

impl X11DisplaySpec {
    /// Parses a standard X11 display string into its protocol, host, display, and screen parts.
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty X11 display string".into()));
        }

        let (protocol, rest) = if let Some((proto, remainder)) = trimmed.split_once('/') {
            if proto.is_empty() {
                (None, trimmed)
            } else {
                (Some(proto.to_string()), remainder)
            }
        } else {
            (None, trimmed)
        };

        let (host_part, num_part) = rest.rsplit_once(':').ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid X11 display string (missing ':'): {raw}"))
        })?;

        if num_part.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "invalid X11 display string (missing display number): {raw}"
            )));
        }

        let (disp_str, screen_str) = match num_part.split_once('.') {
            Some((d, s)) => (d, Some(s)),
            None => (num_part, None),
        };

        let display = disp_str.parse::<u32>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid X11 display number in '{raw}'"))
        })?;

        let screen = match screen_str {
            Some("") => {
                return Err(VlcError::InvalidArg(format!(
                    "empty X11 screen number in '{raw}'"
                )));
            }
            Some(s) => s.parse::<u32>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid X11 screen number in '{raw}'"))
            })?,
            None => 0,
        };

        let host = if host_part.is_empty() {
            None
        } else {
            Some(host_part.to_string())
        };

        Ok(Self {
            protocol,
            host,
            display,
            screen,
        })
    }
}

/// Pure-Rust representation of `xcb_connection_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbConnection {
    pub id: u64,
    pub display: String,
    pub screen: u32,
    pub connected: bool,
    pub error_code: i32,
}

impl XcbConnection {
    /// Mirrors `xcb_connection_has_error(conn)`.
    pub fn has_error(&self) -> bool {
        self.error_code != 0 || !self.connected
    }
}

/// Abstraction over `xcb_connect` and `xcb_disconnect`.
pub trait XcbConnector: fmt::Debug + Send + Sync {
    /// Opens an XCB connection for an optional X11 display name (`None` means default `DISPLAY`).
    fn connect(&self, display: Option<&str>) -> XcbConnection;

    /// Closes an XCB connection (`xcb_disconnect`).
    fn disconnect(&self, conn: &mut XcbConnection);
}

/// Default pure-Rust XCB connector validating `DISPLAY` specifications.
#[derive(Debug, Default, Clone, Copy)]
pub struct StandardXcbConnector;

impl XcbConnector for StandardXcbConnector {
    fn connect(&self, display: Option<&str>) -> XcbConnection {
        let resolved = match display {
            Some(d) => d.to_string(),
            None => match std::env::var("DISPLAY") {
                Ok(env_d) if !env_d.trim().is_empty() => env_d,
                _ => {
                    return XcbConnection {
                        id: 0,
                        display: "default".to_string(),
                        screen: 0,
                        connected: false,
                        error_code: 1,
                    };
                }
            },
        };

        match X11DisplaySpec::parse(&resolved) {
            Ok(spec) => XcbConnection {
                id: u64::from(spec.display) + 1,
                display: resolved,
                screen: spec.screen,
                connected: true,
                error_code: 0,
            },
            Err(_) => XcbConnection {
                id: 0,
                display: resolved,
                screen: 0,
                connected: false,
                error_code: 1,
            },
        }
    }

    fn disconnect(&self, conn: &mut XcbConnection) {
        conn.connected = false;
    }
}

/// Opaque Vulkan instance handle (`VkInstance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VkInstance(pub u64);

/// Opaque Vulkan surface handle (`VkSurfaceKHR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VkSurfaceKhr(pub u64);

/// Safe Rust equivalent of `VkXcbSurfaceCreateInfoKHR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VkXcbSurfaceCreateInfoKhr {
    pub s_type: u32,
    pub flags: u32,
    pub connection_id: u64,
    pub window: u32,
}

/// Function pointer type matching `PFN_vkCreateXcbSurfaceKHR`.
pub type CreateXcbSurfaceKhrFn = fn(VkInstance, &VkXcbSurfaceCreateInfoKhr) -> Result<VkSurfaceKhr, i32>;

/// Procedure lookup table matching `vlc_vk_instance_t` in `instance.h`.
#[derive(Clone)]
pub struct VlcVkInstance {
    pub instance: VkInstance,
    pub create_xcb_surface_khr: Option<CreateXcbSurfaceKhrFn>,
}

impl fmt::Debug for VlcVkInstance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcVkInstance")
            .field("instance", &self.instance)
            .field(
                "has_create_xcb_surface_khr",
                &self.create_xcb_surface_khr.is_some(),
            )
            .finish()
    }
}

impl VlcVkInstance {
    /// Creates a Vulkan instance wrapper with an optional `vkCreateXcbSurfaceKHR` proc.
    pub fn new(instance: VkInstance, create_xcb_surface_khr: Option<CreateXcbSurfaceKhrFn>) -> Self {
        Self {
            instance,
            create_xcb_surface_khr,
        }
    }

    /// Resolves a Vulkan instance procedure by name (`get_proc_address`).
    pub fn get_proc_address(&self, proc_name: &str) -> Option<CreateXcbSurfaceKhrFn> {
        if proc_name == VK_CREATE_XCB_SURFACE_KHR_PROC {
            self.create_xcb_surface_khr
        } else {
            None
        }
    }
}

/// Platform operations table (`struct vlc_vk_platform_operations`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcVkPlatformOps {
    pub name: &'static str,
    pub has_close: bool,
    pub has_create_surface: bool,
}

/// Static `platform_ops` table from `platform_xcb.c`.
pub const PLATFORM_OPS: VlcVkPlatformOps = VlcVkPlatformOps {
    name: MODULE_SHORTNAME,
    has_close: true,
    has_create_surface: true,
};

/// Safe Rust representation of `vlc_vk_platform_t` for the XCB backend.
#[derive(Debug)]
pub struct VlcVkPlatform {
    pub window: VlcWindow,
    pub platform_sys: Option<XcbConnection>,
    pub platform_ext: Option<&'static str>,
    pub ops: Option<VlcVkPlatformOps>,
    pub errors: Vec<String>,
    connector: Box<dyn XcbConnector>,
}

impl VlcVkPlatform {
    /// Creates an uninitialized platform context using `StandardXcbConnector`.
    pub fn new(window: VlcWindow) -> Self {
        Self::with_connector(window, Box::new(StandardXcbConnector))
    }

    /// Creates an uninitialized platform context with a custom `XcbConnector`.
    pub fn with_connector(window: VlcWindow, connector: Box<dyn XcbConnector>) -> Self {
        Self {
            window,
            platform_sys: None,
            platform_ext: None,
            ops: None,
            errors: Vec::new(),
            connector,
        }
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

impl Drop for VlcVkPlatform {
    fn drop(&mut self) {
        if self.platform_sys.is_some() {
            close_platform(self);
        }
    }
}

/// Initializes the Vulkan XCB platform (`InitPlatform`).
///
/// Verifies `VLC_WINDOW_TYPE_XID`, connects to the X11 server via `xcb_connect`,
/// checks `xcb_connection_has_error`, and populates `platform_sys`, `platform_ext`,
/// and `ops` on success.
pub fn init_platform(vk: &mut VlcVkPlatform) -> VlcResult<()> {
    if vk.window.window_type != VlcWindowType::Xid {
        return Err(VlcError::Generic(
            "unsupported window type for Vulkan XCB platform".into(),
        ));
    }

    let mut conn = vk.connector.connect(vk.window.display.x11.as_deref());
    if conn.has_error() {
        let msg = format!(
            "Failed connecting to X server ({})",
            vk.window.display.x11.as_deref().unwrap_or("default")
        );
        vk.log_err(msg.clone());
        vk.connector.disconnect(&mut conn);
        return Err(VlcError::Generic(msg));
    }

    vk.platform_sys = Some(conn);
    vk.platform_ext = Some(VK_KHR_XCB_SURFACE_EXTENSION_NAME);
    vk.ops = Some(PLATFORM_OPS);

    Ok(())
}

/// Closes the Vulkan XCB platform and disconnects from the X server (`ClosePlatform`).
pub fn close_platform(vk: &mut VlcVkPlatform) {
    if let Some(mut conn) = vk.platform_sys.take() {
        vk.connector.disconnect(&mut conn);
    }
    vk.platform_ext = None;
    vk.ops = None;
}

/// Creates a `VkSurfaceKHR` backed by the XCB connection and XID window (`CreateSurface`).
pub fn create_surface(vk: &mut VlcVkPlatform, inst: &VlcVkInstance) -> VlcResult<VkSurfaceKhr> {
    let conn = vk.platform_sys.as_ref().ok_or_else(|| {
        VlcError::InvalidArg("Vulkan XCB platform is not initialized".into())
    })?;

    if conn.has_error() {
        return Err(VlcError::Generic(
            "XCB connection is in an error state".into(),
        ));
    }

    let window_xid = match vk.window.handle {
        VlcWindowHandle::Xid(xid) => xid,
        _ => {
            return Err(VlcError::InvalidArg(
                "window handle is not an X11 XID".into(),
            ));
        }
    };

    let create_xcb_surface_khr = inst
        .get_proc_address(VK_CREATE_XCB_SURFACE_KHR_PROC)
        .ok_or_else(|| {
            VlcError::Unsupported(format!(
                "missing Vulkan proc address: {VK_CREATE_XCB_SURFACE_KHR_PROC}"
            ))
        })?;

    let xinfo = VkXcbSurfaceCreateInfoKhr {
        s_type: VK_STRUCTURE_TYPE_XCB_SURFACE_CREATE_INFO_KHR,
        flags: 0,
        connection_id: conn.id,
        window: window_xid,
    };

    match create_xcb_surface_khr(inst.instance, &xinfo) {
        Ok(surface) => Ok(surface),
        Err(vk_err) if vk_err != VK_SUCCESS => {
            vk.log_err("Failed creating XCB surface");
            Err(VlcError::Generic("Failed creating XCB surface".into()))
        }
        Err(_) => {
            vk.log_err("Failed creating XCB surface");
            Err(VlcError::Generic("Failed creating XCB surface".into()))
        }
    }
}

/// Returns the static VLC plugin descriptor for `platform_xcb.c`.
pub const fn module_descriptor() -> VlcVulkanPlatformModuleDescriptor {
    VLC_VK_XCB_MODULE
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[derive(Debug)]
    struct MockXcbConnector {
        fail_connect: bool,
        disconnect_calls: Arc<AtomicUsize>,
    }

    impl XcbConnector for MockXcbConnector {
        fn connect(&self, display: Option<&str>) -> XcbConnection {
            XcbConnection {
                id: if self.fail_connect { 0 } else { 42 },
                display: display.unwrap_or("default").to_string(),
                screen: 0,
                connected: !self.fail_connect,
                error_code: if self.fail_connect { 1 } else { 0 },
            }
        }

        fn disconnect(&self, conn: &mut XcbConnection) {
            self.disconnect_calls.fetch_add(1, Ordering::SeqCst);
            conn.connected = false;
        }
    }

    fn ok_create_surface(
        inst: VkInstance,
        info: &VkXcbSurfaceCreateInfoKhr,
    ) -> Result<VkSurfaceKhr, i32> {
        assert_eq!(info.s_type, VK_STRUCTURE_TYPE_XCB_SURFACE_CREATE_INFO_KHR);
        assert_ne!(info.connection_id, 0);
        Ok(VkSurfaceKhr(inst.0 ^ u64::from(info.window)))
    }

    fn fail_create_surface(
        _inst: VkInstance,
        _info: &VkXcbSurfaceCreateInfoKhr,
    ) -> Result<VkSurfaceKhr, i32> {
        Err(-3) // VK_ERROR_INITIALIZATION_FAILED
    }

    #[test]
    fn reject_non_xid_window_and_parse_display() {
        let non_xid = VlcWindow {
            window_type: VlcWindowType::Wayland,
            display: VlcWindowDisplay::default(),
            handle: VlcWindowHandle::Opaque(99),
        };
        let mut vk = VlcVkPlatform::new(non_xid);
        assert!(init_platform(&mut vk).is_err());
        assert!(vk.platform_sys.is_none());

        let spec = X11DisplaySpec::parse("localhost:10.2").expect("valid X11 display");
        assert_eq!(spec.host.as_deref(), Some("localhost"));
        assert_eq!(spec.display, 10);
        assert_eq!(spec.screen, 2);
        assert!(X11DisplaySpec::parse("invalid_without_colon").is_err());
    }

    #[test]
    fn init_create_surface_and_close_lifecycle() {
        let disconnects = Arc::new(AtomicUsize::new(0));
        let connector = Box::new(MockXcbConnector {
            fail_connect: false,
            disconnect_calls: Arc::clone(&disconnects),
        });
        let win = VlcWindow::new_x11(0x0123_4567, Some(":0"));
        let mut vk = VlcVkPlatform::with_connector(win, connector);

        init_platform(&mut vk).expect("init_platform should succeed");
        assert_eq!(vk.platform_ext, Some(VK_KHR_XCB_SURFACE_EXTENSION_NAME));
        assert_eq!(vk.ops, Some(PLATFORM_OPS));

        let inst = VlcVkInstance::new(VkInstance(0xABCD_0000), Some(ok_create_surface));
        let surface = create_surface(&mut vk, &inst).expect("surface creation should succeed");
        assert_eq!(surface, VkSurfaceKhr(0xABCD_0000 ^ 0x0123_4567));

        close_platform(&mut vk);
        assert!(vk.platform_sys.is_none());
        assert!(vk.ops.is_none());
        assert_eq!(disconnects.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn connect_error_disconnects_and_logs_default_display() {
        let disconnects = Arc::new(AtomicUsize::new(0));
        let connector = Box::new(MockXcbConnector {
            fail_connect: true,
            disconnect_calls: Arc::clone(&disconnects),
        });
        let win = VlcWindow::new_x11(1, Option::<String>::None);
        let mut vk = VlcVkPlatform::with_connector(win, connector);

        let err = init_platform(&mut vk).expect_err("connection failure should error");
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(disconnects.load(Ordering::SeqCst), 1);
        assert_eq!(
            vk.errors,
            vec!["Failed connecting to X server (default)".to_string()]
        );
    }

    #[test]
    fn create_surface_failure_logs_and_returns_generic_error() {
        let win = VlcWindow::new_x11(42, Some(":1.0"));
        let mut vk = VlcVkPlatform::new(win);
        init_platform(&mut vk).expect("explicit :1.0 display should parse and connect");

        let inst = VlcVkInstance::new(VkInstance(1), Some(fail_create_surface));
        let err = create_surface(&mut vk, &inst).expect_err("surface creation should fail");
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(vk.errors, vec!["Failed creating XCB surface".to_string()]);
        assert_eq!(module_descriptor().shortcut, "vk_x11");
        assert_eq!(module_descriptor().score, 50);
    }
}
