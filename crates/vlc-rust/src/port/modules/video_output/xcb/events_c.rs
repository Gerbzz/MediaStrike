//! Pure-Rust port of `videolan/vlc` `modules/video_output/xcb/events.c`
//! (and common declarations from `modules/video_output/xcb/events.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/xcb/events.c` ("X C Bindings VLC video output events handling")
//! - Copyright © 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Module name exported by `events.c` (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "xcb";

/// Null XCB cursor sentinel (`XCB_CURSOR_NONE` in `events.h`).
pub const XCB_CURSOR_NONE: XcbCursor = 0;

/// Bitmask extracting the X11 event opcode from `response_type` (`ev->response_type & 0x7f`).
pub const XCB_EVENT_RESPONSE_TYPE_MASK: u8 = 0x7f;

/// Bit indicating an event originated from `SendEvent` (`0x80`).
pub const XCB_SEND_EVENT_MASK: u8 = 0x80;

/// X11 `MappingNotify` event opcode (`XCB_MAPPING_NOTIFY`).
pub const XCB_MAPPING_NOTIFY: u8 = 34;

/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// XCB cursor identifier (`xcb_cursor_t`).
pub type XcbCursor = u32;

/// Log severity level mirroring `vlc_error` / `vlc_debug` usage in `events.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcLogLevel {
    Error,
    Debug,
}

/// Captured log entry emitted through [`VlcLogger`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogEntry {
    pub level: VlcLogLevel,
    pub message: String,
}

/// Logger interface mirroring `struct vlc_logger *`.
pub trait VlcLogger {
    fn log(&mut self, level: VlcLogLevel, message: String);

    fn error(&mut self, message: impl Into<String>) {
        self.log(VlcLogLevel::Error, message.into());
    }

    fn debug(&mut self, message: impl Into<String>) {
        self.log(VlcLogLevel::Debug, message.into());
    }
}

/// In-memory logger collecting log entries in order.
#[derive(Debug, Default, Clone)]
pub struct BufferedLogger {
    pub entries: Vec<VlcLogEntry>,
}

impl BufferedLogger {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl VlcLogger for BufferedLogger {
    fn log(&mut self, level: VlcLogLevel, message: String) {
        self.entries.push(VlcLogEntry { level, message });
    }
}

/// No-op logger discarding all messages.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullLogger;

impl VlcLogger for NullLogger {
    fn log(&mut self, _level: VlcLogLevel, _message: String) {}
}

/// Void request cookie (`xcb_void_cookie_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XcbVoidCookie {
    pub sequence: u32,
}

/// Generic X11 protocol error (`xcb_generic_error_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XcbGenericError {
    pub response_type: u8,
    pub error_code: u8,
    pub sequence: u16,
    pub resource_id: u32,
    pub minor_code: u16,
    pub major_code: u8,
}

/// Generic X11 event (`xcb_generic_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbGenericEvent {
    pub response_type: u8,
    pub sequence: u16,
    pub payload: Vec<u8>,
}

impl XcbGenericEvent {
    pub fn new(response_type: u8, sequence: u16) -> Self {
        Self {
            response_type,
            sequence,
            payload: Vec::new(),
        }
    }

    /// Returns the stripped event opcode (`response_type & 0x7f`).
    pub const fn event_type(&self) -> u8 {
        self.response_type & XCB_EVENT_RESPONSE_TYPE_MASK
    }
}

/// XCB screen descriptor (`xcb_screen_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XcbScreen {
    pub root: XcbWindow,
    pub default_colormap: u32,
    pub white_pixel: u32,
    pub black_pixel: u32,
    pub width_in_pixels: u16,
    pub height_in_pixels: u16,
    pub width_in_millimeters: u16,
    pub height_in_millimeters: u16,
    pub root_depth: u8,
    pub root_visual: u32,
}

/// X11 connection setup data (`xcb_setup_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XcbSetup {
    pub protocol_major_version: u16,
    pub protocol_minor_version: u16,
    pub release_number: u32,
    pub vendor: String,
    pub roots: Vec<XcbScreen>,
}

/// Reply to `xcb_get_geometry` (`xcb_get_geometry_reply_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct XcbGeometryReply {
    pub depth: u8,
    pub root: XcbWindow,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
}

/// VLC window backend type (`vlc_window_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcWindowType {
    Dummy,
    Xid,
    Hwnd,
    NsObject,
    Wayland,
    Other(u32),
}

/// Native window handle (`wnd->handle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Xid(XcbWindow),
}

/// Display handle (`wnd->display`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcWindowDisplay {
    pub x11: Option<String>,
}

/// VLC video window descriptor (`vlc_window_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display: VlcWindowDisplay,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    pub fn new_x11(display: Option<impl Into<String>>, xid: XcbWindow) -> Self {
        Self {
            window_type: VlcWindowType::Xid,
            display: VlcWindowDisplay {
                x11: display.map(Into::into),
            },
            handle: VlcWindowHandle::Xid(xid),
        }
    }
}

/// Pure-Rust XCB connection state (`xcb_connection_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XcbConnection {
    display: Option<String>,
    connected: bool,
    error_state: bool,
    setup: XcbSetup,
    request_errors: HashMap<u32, XcbGenericError>,
    geometries: HashMap<XcbWindow, XcbGeometryReply>,
    event_queue: VecDeque<XcbGenericEvent>,
    next_sequence: u32,
}

impl XcbConnection {
    /// Creates an active, healthy XCB connection with the supplied server setup.
    pub fn new(display: Option<String>, setup: XcbSetup) -> Self {
        Self {
            display,
            connected: true,
            error_state: false,
            setup,
            request_errors: HashMap::new(),
            geometries: HashMap::new(),
            event_queue: VecDeque::new(),
            next_sequence: 1,
        }
    }

    /// Creates a connection in an error state (mirroring a failed `xcb_connect`).
    pub fn failed(display: Option<String>) -> Self {
        Self {
            display,
            connected: false,
            error_state: true,
            setup: XcbSetup::default(),
            request_errors: HashMap::new(),
            geometries: HashMap::new(),
            event_queue: VecDeque::new(),
            next_sequence: 1,
        }
    }

    /// Mirrors `xcb_connection_has_error(conn)`.
    pub fn has_error(&self) -> bool {
        self.error_state || !self.connected
    }

    /// Marks or clears an X server connection failure.
    pub fn set_error(&mut self, has_error: bool) {
        self.error_state = has_error;
    }

    /// Mirrors `xcb_disconnect(conn)`.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Returns whether the connection is still open.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the display string used to open this connection.
    pub fn display(&self) -> Option<&str> {
        self.display.as_deref()
    }

    /// Mirrors `xcb_get_setup(conn)`.
    pub fn setup(&self) -> &XcbSetup {
        &self.setup
    }

    /// Registers a window's geometry reply for `get_geometry`.
    pub fn register_geometry(&mut self, window: XcbWindow, geometry: XcbGeometryReply) {
        self.geometries.insert(window, geometry);
    }

    /// Mirrors `xcb_get_geometry` + `xcb_get_geometry_reply`.
    pub fn get_geometry(&self, window: XcbWindow) -> Option<XcbGeometryReply> {
        if self.has_error() {
            return None;
        }
        self.geometries.get(&window).copied()
    }

    /// Allocates a monotonically increasing request cookie.
    pub fn allocate_cookie(&mut self) -> XcbVoidCookie {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        XcbVoidCookie { sequence }
    }

    /// Attaches an X11 error to an issued request cookie.
    pub fn inject_request_error(&mut self, cookie: XcbVoidCookie, error: XcbGenericError) {
        self.request_errors.insert(cookie.sequence, error);
    }

    /// Mirrors `xcb_request_check(conn, ck)`.
    pub fn request_check(&mut self, cookie: XcbVoidCookie) -> Option<XcbGenericError> {
        self.request_errors.remove(&cookie.sequence)
    }

    /// Enqueues an incoming X11 event for `poll_for_event`.
    pub fn push_event(&mut self, event: XcbGenericEvent) {
        self.event_queue.push_back(event);
    }

    /// Mirrors `xcb_poll_for_event(conn)`.
    pub fn poll_for_event(&mut self) -> Option<XcbGenericEvent> {
        self.event_queue.pop_front()
    }
}

/// Strategy trait for establishing XCB connections (`xcb_connect`).
pub trait XcbConnector {
    fn connect(&mut self, display: Option<&str>) -> XcbConnection;
}

/// Default pure-Rust connector (fails to connect since no external X11 socket is bound).
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultXcbConnector;

impl XcbConnector for DefaultXcbConnector {
    fn connect(&mut self, display: Option<&str>) -> XcbConnection {
        XcbConnection::failed(display.map(ToOwned::to_owned))
    }
}

/// In-memory connector keyed by display string for deterministic testing and virtual X11 setups.
#[derive(Debug, Default, Clone)]
pub struct MockXcbConnector {
    pub connections: HashMap<Option<String>, XcbConnection>,
}

impl MockXcbConnector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, display: Option<impl Into<String>>, conn: XcbConnection) {
        self.connections.insert(display.map(Into::into), conn);
    }
}

impl XcbConnector for MockXcbConnector {
    fn connect(&mut self, display: Option<&str>) -> XcbConnection {
        let key = display.map(ToOwned::to_owned);
        self.connections
            .get(&key)
            .cloned()
            .unwrap_or_else(|| XcbConnection::failed(key))
    }
}

/// Checks for an XCB error (`vlc_xcb_error_Check`).
///
/// Returns `0` when no error occurred, or the non-zero X11 `error_code` after
/// logging `"<str_ctx>: X11 error <code>"`.
pub fn vlc_xcb_error_check(
    log: &mut impl VlcLogger,
    conn: &mut XcbConnection,
    str_ctx: &str,
    ck: XcbVoidCookie,
) -> i32 {
    if let Some(err) = conn.request_check(ck) {
        let code = err.error_code;
        log.error(format!("{str_ctx}: X11 error {code}"));
        assert!(code != 0, "XCB error code must not be zero");
        return i32::from(code);
    }
    0
}

/// Connect to the X server (`Connect`).
fn connect(
    log: &mut impl VlcLogger,
    display: Option<&str>,
    connector: &mut impl XcbConnector,
) -> Option<XcbConnection> {
    let mut conn = connector.connect(display);
    if conn.has_error() {
        log.error(format!(
            "cannot connect to X server ({})",
            display.unwrap_or("default")
        ));
        conn.disconnect();
        return None;
    }

    let setup = conn.setup();
    log.debug(format!(
        "connected to X{}.{} server",
        setup.protocol_major_version, setup.protocol_minor_version
    ));
    log.debug(format!(" vendor : {}", setup.vendor));
    log.debug(format!(" version: {}", setup.release_number));
    Some(conn)
}

/// Find screen matching a given root window (`FindScreen`).
fn find_screen<'a>(
    log: &mut impl VlcLogger,
    conn: &'a XcbConnection,
    root: XcbWindow,
) -> Option<&'a XcbScreen> {
    for screen in &conn.setup().roots {
        if screen.root == root {
            log.debug(format!("using screen 0x{root:x}"));
            return Some(screen);
        }
    }
    log.error("window screen not found");
    None
}

/// Allocates an XCB connection and resolves the screen for a parent `VlcWindow`
/// using a caller-provided [`XcbConnector`] (`vlc_xcb_parent_Create`).
pub fn vlc_xcb_parent_create_with(
    log: &mut impl VlcLogger,
    wnd: &VlcWindow,
    connector: &mut impl XcbConnector,
) -> VlcResult<(XcbConnection, XcbScreen)> {
    if wnd.window_type != VlcWindowType::Xid {
        log.error("window not available");
        return Err(VlcError::Unsupported("window not available".to_string()));
    }

    let mut conn = connect(log, wnd.display.x11.as_deref(), connector)
        .ok_or_else(|| VlcError::Generic("cannot connect to X server".to_string()))?;

    let xid = match wnd.handle {
        VlcWindowHandle::Xid(id) => id,
        VlcWindowHandle::None => {
            log.error("window not valid");
            conn.disconnect();
            return Err(VlcError::Generic("window not valid".to_string()));
        }
    };

    let Some(geo) = conn.get_geometry(xid) else {
        log.error("window not valid");
        conn.disconnect();
        return Err(VlcError::Generic("window not valid".to_string()));
    };

    let Some(screen) = find_screen(log, &conn, geo.root).cloned() else {
        conn.disconnect();
        return Err(VlcError::Generic("window screen not found".to_string()));
    };

    Ok((conn, screen))
}

/// Allocates an XCB connection and resolves the screen for a parent `VlcWindow`
/// using [`DefaultXcbConnector`] (`vlc_xcb_parent_Create`).
pub fn vlc_xcb_parent_create(
    log: &mut impl VlcLogger,
    wnd: &VlcWindow,
) -> VlcResult<(XcbConnection, XcbScreen)> {
    let mut connector = DefaultXcbConnector;
    vlc_xcb_parent_create_with(log, wnd, &mut connector)
}

/// Process an X11 event (`ProcessEvent`).
fn process_event(log: &mut impl VlcLogger, ev: XcbGenericEvent) -> VlcResult<()> {
    match ev.response_type & XCB_EVENT_RESPONSE_TYPE_MASK {
        XCB_MAPPING_NOTIFY => {}
        _ => {
            log.debug(format!("unhandled event {}", ev.response_type));
        }
    }
    Ok(())
}

/// Processes pending XCB events and checks for connection failures (`vlc_xcb_Manage`).
pub fn vlc_xcb_manage(log: &mut impl VlcLogger, conn: &mut XcbConnection) -> VlcResult<()> {
    while let Some(ev) = conn.poll_for_event() {
        process_event(log, ev)?;
    }

    if conn.has_error() {
        log.error("X server failure");
        return Err(VlcError::Generic("X server failure".to_string()));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_setup() -> XcbSetup {
        XcbSetup {
            protocol_major_version: 11,
            protocol_minor_version: 0,
            release_number: 12101009,
            vendor: "The X.Org Foundation".to_string(),
            roots: vec![
                XcbScreen {
                    root: 0x0000_0100,
                    width_in_pixels: 1920,
                    height_in_pixels: 1080,
                    root_depth: 24,
                    ..XcbScreen::default()
                },
                XcbScreen {
                    root: 0x0000_0200,
                    width_in_pixels: 2560,
                    height_in_pixels: 1440,
                    root_depth: 24,
                    ..XcbScreen::default()
                },
            ],
        }
    }

    #[test]
    fn error_check_handles_success_and_error_cookie() {
        let mut log = BufferedLogger::new();
        let mut conn = XcbConnection::new(Some(":0".to_string()), sample_setup());

        let ok_cookie = conn.allocate_cookie();
        assert_eq!(vlc_xcb_error_check(&mut log, &mut conn, "MapWindow", ok_cookie), 0);
        assert!(log.entries.is_empty());

        let err_cookie = conn.allocate_cookie();
        conn.inject_request_error(
            err_cookie,
            XcbGenericError {
                response_type: 0,
                error_code: 3, // BadWindow
                sequence: err_cookie.sequence as u16,
                resource_id: 0x1234,
                minor_code: 0,
                major_code: 8,
            },
        );
        assert_eq!(
            vlc_xcb_error_check(&mut log, &mut conn, "MapWindow", err_cookie),
            3
        );
        assert_eq!(
            log.entries,
            vec![VlcLogEntry {
                level: VlcLogLevel::Error,
                message: "MapWindow: X11 error 3".to_string(),
            }]
        );
        // Consumed error cookie is cleared on subsequent check.
        assert_eq!(vlc_xcb_error_check(&mut log, &mut conn, "MapWindow", err_cookie), 0);
    }

    #[test]
    fn parent_create_validates_window_type_geometry_and_screen() {
        let mut log = BufferedLogger::new();
        let non_x11 = VlcWindow {
            window_type: VlcWindowType::Wayland,
            display: VlcWindowDisplay::default(),
            handle: VlcWindowHandle::None,
        };
        assert_eq!(
            vlc_xcb_parent_create(&mut log, &non_x11),
            Err(VlcError::Unsupported("window not available".to_string()))
        );

        let mut connector = MockXcbConnector::new();
        let conn = XcbConnection::new(Some(":1".to_string()), sample_setup());
        connector.insert(Some(":1"), conn);

        // Missing geometry -> VLC_EGENERIC ("window not valid")
        let missing_geo_wnd = VlcWindow::new_x11(Some(":1"), 0x9999);
        assert_eq!(
            vlc_xcb_parent_create_with(&mut log, &missing_geo_wnd, &mut connector),
            Err(VlcError::Generic("window not valid".to_string()))
        );

        // Geometry pointing to unknown root -> VLC_EGENERIC ("window screen not found")
        let mut conn_bad_root = XcbConnection::new(Some(":2".to_string()), sample_setup());
        conn_bad_root.register_geometry(
            0x4444,
            XcbGeometryReply {
                root: 0xDEAD_BEEF,
                ..XcbGeometryReply::default()
            },
        );
        connector.insert(Some(":2"), conn_bad_root);
        let bad_root_wnd = VlcWindow::new_x11(Some(":2"), 0x4444);
        assert_eq!(
            vlc_xcb_parent_create_with(&mut log, &bad_root_wnd, &mut connector),
            Err(VlcError::Generic("window screen not found".to_string()))
        );
    }

    #[test]
    fn parent_create_succeeds_and_selects_matching_screen() {
        let mut log = BufferedLogger::new();
        let mut conn = XcbConnection::new(Some(":0".to_string()), sample_setup());
        conn.register_geometry(
            0x0040_0001,
            XcbGeometryReply {
                depth: 24,
                root: 0x0000_0200,
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
                border_width: 0,
            },
        );

        let mut connector = MockXcbConnector::new();
        connector.insert(Some(":0"), conn);

        let wnd = VlcWindow::new_x11(Some(":0"), 0x0040_0001);
        let (created_conn, screen) =
            vlc_xcb_parent_create_with(&mut log, &wnd, &mut connector).expect("should succeed");

        assert!(created_conn.is_connected());
        assert_eq!(screen.root, 0x0000_0200);
        assert_eq!(screen.width_in_pixels, 2560);
        assert_eq!(
            log.entries,
            vec![
                VlcLogEntry {
                    level: VlcLogLevel::Debug,
                    message: "connected to X11.0 server".to_string(),
                },
                VlcLogEntry {
                    level: VlcLogLevel::Debug,
                    message: " vendor : The X.Org Foundation".to_string(),
                },
                VlcLogEntry {
                    level: VlcLogLevel::Debug,
                    message: " version: 12101009".to_string(),
                },
                VlcLogEntry {
                    level: VlcLogLevel::Debug,
                    message: "using screen 0x200".to_string(),
                },
            ]
        );
    }

    #[test]
    fn manage_drains_events_and_detects_connection_failure() {
        let mut log = BufferedLogger::new();
        let mut conn = XcbConnection::new(None, sample_setup());

        // Raw MappingNotify and SendEvent-masked MappingNotify should both be silently handled.
        conn.push_event(XcbGenericEvent::new(XCB_MAPPING_NOTIFY, 1));
        conn.push_event(XcbGenericEvent::new(
            XCB_MAPPING_NOTIFY | XCB_SEND_EVENT_MASK,
            2,
        ));
        // Expose (12) is unhandled and logged at debug level.
        conn.push_event(XcbGenericEvent::new(12, 3));

        assert_eq!(vlc_xcb_manage(&mut log, &mut conn), Ok(()));
        assert_eq!(
            log.entries,
            vec![VlcLogEntry {
                level: VlcLogLevel::Debug,
                message: "unhandled event 12".to_string(),
            }]
        );

        conn.set_error(true);
        assert_eq!(
            vlc_xcb_manage(&mut log, &mut conn),
            Err(VlcError::Generic("X server failure".to_string()))
        );
        assert_eq!(
            log.entries.last(),
            Some(&VlcLogEntry {
                level: VlcLogLevel::Error,
                message: "X server failure".to_string(),
            })
        );
    }
}
