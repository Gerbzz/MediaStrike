//! Pure-Rust port of `videolan/vlc` header `modules/video_output/xcb/events.h`
//! (X C Bindings VLC module common header and event/connection helpers).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/xcb/events.h` (and `events.c` contracts)
//! - Copyright (C) 2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// Standard VLC numeric status codes matching `include/vlc_common.h`.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOTSUP: i32 = -6;

/// XCB cursor identifier (`xcb_cursor_t`).
pub type XcbCursor = u32;
/// XCB window identifier (`xcb_window_t`).
pub type XcbWindow = u32;

/// Sentinel indicating no XCB cursor (`XCB_CURSOR_NONE`).
///
/// Upstream C definition: `#define XCB_CURSOR_NONE ((xcb_cursor_t) 0U)`.
pub const XCB_CURSOR_NONE: XcbCursor = 0;

/// X11 `MappingNotify` event opcode (`XCB_MAPPING_NOTIFY`).
pub const XCB_MAPPING_NOTIFY: u8 = 34;

/// Bitmask stripping the `SendEvent` bit (`0x80`) from `response_type`.
pub const XCB_EVENT_RESPONSE_TYPE_MASK: u8 = 0x7f;

/// C-style type aliases matching `events.h`.
#[allow(non_camel_case_types)]
pub type xcb_cursor_t = XcbCursor;
#[allow(non_camel_case_types)]
pub type xcb_window_t = XcbWindow;
#[allow(non_camel_case_types)]
pub type xcb_void_cookie_t = XcbVoidCookie;
#[allow(non_camel_case_types)]
pub type xcb_generic_error_t = XcbGenericError;
#[allow(non_camel_case_types)]
pub type xcb_generic_event_t = XcbGenericEvent;
#[allow(non_camel_case_types)]
pub type xcb_screen_t = XcbScreen;
#[allow(non_camel_case_types)]
pub type xcb_connection_t = XcbConnection;
#[allow(non_camel_case_types)]
pub type vlc_window_t = VlcWindow;
#[allow(non_camel_case_types)]
pub type vlc_logger = VlcLogger;

/// Log severity level recorded by [`VlcLogger`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Error,
    Warning,
    Info,
    Debug,
}

/// Structured log entry emitted by XCB helper functions.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Pure-Rust representation of `struct vlc_logger`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLogger {
    entries: Vec<LogEntry>,
}

impl VlcLogger {
    /// Creates an empty logger sink.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Logs a message at the specified severity level.
    pub fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.entries.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    /// Logs an error message (`vlc_error`).
    pub fn error(&mut self, message: impl Into<String>) {
        self.log(LogLevel::Error, message);
    }

    /// Logs a debug message (`vlc_debug`).
    pub fn debug(&mut self, message: impl Into<String>) {
        self.log(LogLevel::Debug, message);
    }

    /// Returns all recorded log entries in chronological order.
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    /// Clears recorded log entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// XCB void request cookie (`xcb_void_cookie_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct XcbVoidCookie {
    pub sequence: u32,
}

impl XcbVoidCookie {
    /// Creates a cookie for a given X11 request sequence number.
    pub const fn new(sequence: u32) -> Self {
        Self { sequence }
    }
}

/// XCB protocol error record (`xcb_generic_error_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct XcbGenericError {
    pub response_type: u8,
    pub error_code: u8,
    pub sequence: u16,
    pub resource_id: u32,
    pub minor_code: u16,
    pub major_code: u8,
    pub full_sequence: u32,
}

/// XCB generic event record (`xcb_generic_event_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct XcbGenericEvent {
    pub response_type: u8,
    pub pad0: u8,
    pub sequence: u16,
    pub pad: [u32; 7],
    pub full_sequence: u32,
}

impl XcbGenericEvent {
    /// Creates a minimal generic event with the specified `response_type`.
    pub const fn with_response_type(response_type: u8) -> Self {
        Self {
            response_type,
            pad0: 0,
            sequence: 0,
            pad: [0; 7],
            full_sequence: 0,
        }
    }

    /// Returns the base event type with the `SendEvent` bit (`0x80`) masked out.
    pub const fn event_type(&self) -> u8 {
        self.response_type & XCB_EVENT_RESPONSE_TYPE_MASK
    }
}

/// XCB screen descriptor (`xcb_screen_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XcbScreen {
    pub root: XcbWindow,
    pub default_colormap: u32,
    pub white_pixel: u32,
    pub black_pixel: u32,
    pub current_input_masks: u32,
    pub width_in_pixels: u16,
    pub height_in_pixels: u16,
    pub width_in_millimeters: u16,
    pub height_in_millimeters: u16,
    pub min_installed_maps: u16,
    pub max_installed_maps: u16,
    pub root_visual: u32,
    pub backing_stores: u8,
    pub save_unders: u8,
    pub root_depth: u8,
    pub allowed_depths_len: u8,
}

impl XcbScreen {
    /// Creates a screen descriptor for a given root window and pixel dimensions.
    pub const fn new(root: XcbWindow, width_in_pixels: u16, height_in_pixels: u16) -> Self {
        Self {
            root,
            default_colormap: 0,
            white_pixel: 0x00ff_ffff,
            black_pixel: 0,
            current_input_masks: 0,
            width_in_pixels,
            height_in_pixels,
            width_in_millimeters: 0,
            height_in_millimeters: 0,
            min_installed_maps: 1,
            max_installed_maps: 1,
            root_visual: 0,
            backing_stores: 0,
            save_unders: 0,
            root_depth: 24,
            allowed_depths_len: 1,
        }
    }
}

/// X11 window geometry returned by `GetGeometry` (`xcb_get_geometry_reply_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct XcbWindowGeometry {
    pub root: XcbWindow,
    pub x: i16,
    pub y: i16,
    pub width: u16,
    pub height: u16,
    pub border_width: u16,
    pub depth: u8,
}

/// X11 connection setup header (`xcb_setup_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbSetup {
    pub protocol_major_version: u16,
    pub protocol_minor_version: u16,
    pub release_number: u32,
    pub vendor: String,
    pub roots: Vec<XcbScreen>,
}

impl Default for XcbSetup {
    fn default() -> Self {
        Self {
            protocol_major_version: 11,
            protocol_minor_version: 0,
            release_number: 1,
            vendor: String::from("MediaStrike XCB"),
            roots: Vec::new(),
        }
    }
}

/// Backing X server state used to establish a pure-Rust [`XcbConnection`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XcbServerDescriptor {
    pub setup: XcbSetup,
    pub geometries: HashMap<XcbWindow, XcbWindowGeometry>,
    pub connection_error: bool,
}

/// Pure-Rust XCB connection state (`xcb_connection_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbConnection {
    display: Option<String>,
    setup: XcbSetup,
    geometries: HashMap<XcbWindow, XcbWindowGeometry>,
    pending_errors: HashMap<u32, XcbGenericError>,
    event_queue: VecDeque<XcbGenericEvent>,
    has_error: bool,
    disconnected: bool,
}

impl XcbConnection {
    /// Connects to an X server described by `server` for the given `display` name.
    pub fn connect(display: Option<&str>, server: Option<&XcbServerDescriptor>) -> Self {
        match server {
            Some(desc) => Self {
                display: display.map(str::to_owned),
                setup: desc.setup.clone(),
                geometries: desc.geometries.clone(),
                pending_errors: HashMap::new(),
                event_queue: VecDeque::new(),
                has_error: desc.connection_error,
                disconnected: false,
            },
            None => Self {
                display: display.map(str::to_owned),
                setup: XcbSetup::default(),
                geometries: HashMap::new(),
                pending_errors: HashMap::new(),
                event_queue: VecDeque::new(),
                has_error: true,
                disconnected: false,
            },
        }
    }

    /// Returns the display string associated with this connection, if any.
    pub fn display(&self) -> Option<&str> {
        self.display.as_deref()
    }

    /// Returns `true` if the XCB connection is in an error state (`xcb_connection_has_error`).
    pub const fn has_error(&self) -> bool {
        self.has_error || self.disconnected
    }

    /// Sets or clears the connection error flag.
    pub fn set_error(&mut self, has_error: bool) {
        self.has_error = has_error;
    }

    /// Disconnects this XCB connection (`xcb_disconnect`).
    pub fn disconnect(&mut self) {
        self.disconnected = true;
        self.event_queue.clear();
        self.pending_errors.clear();
    }

    /// Returns `true` if [`XcbConnection::disconnect`] has been called.
    pub const fn is_disconnected(&self) -> bool {
        self.disconnected
    }

    /// Returns the server setup data (`xcb_get_setup`).
    pub const fn setup(&self) -> &XcbSetup {
        &self.setup
    }

    /// Registers a checked request error for `cookie` (`xcb_request_check`).
    pub fn record_cookie_error(&mut self, cookie: XcbVoidCookie, err: XcbGenericError) {
        self.pending_errors.insert(cookie.sequence, err);
    }

    /// Checks and removes any error associated with `cookie` (`xcb_request_check`).
    pub fn request_check(&mut self, cookie: XcbVoidCookie) -> Option<XcbGenericError> {
        self.pending_errors.remove(&cookie.sequence)
    }

    /// Looks up geometry for `window` (`xcb_get_geometry_reply`).
    pub fn get_geometry(&self, window: XcbWindow) -> Option<&XcbWindowGeometry> {
        if self.has_error() {
            return None;
        }
        self.geometries.get(&window)
    }

    /// Enqueues an incoming X11 event for subsequent [`vlc_xcb_Manage`] processing.
    pub fn push_event(&mut self, event: XcbGenericEvent) {
        if !self.disconnected {
            self.event_queue.push_back(event);
        }
    }

    /// Polls the next queued X11 event (`xcb_poll_for_event`).
    pub fn poll_for_event(&mut self) -> Option<XcbGenericEvent> {
        self.event_queue.pop_front()
    }
}

/// Supported native window handle types (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    Xid,
    Wayland,
    Hwnd,
    NsObject,
    AndroidNative,
}

/// Pure-Rust representation of `vlc_window_t` passed to [`vlc_xcb_parent_Create`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display_x11: Option<String>,
    pub handle_xid: XcbWindow,
    pub server: Option<XcbServerDescriptor>,
}

impl VlcWindow {
    /// Creates an X11 (`VlcWindowType::Xid`) window descriptor.
    pub fn new_xid(
        display_x11: Option<impl Into<String>>,
        handle_xid: XcbWindow,
        server: Option<XcbServerDescriptor>,
    ) -> Self {
        Self {
            window_type: VlcWindowType::Xid,
            display_x11: display_x11.map(Into::into),
            handle_xid,
            server,
        }
    }
}

/// Connects to the X server and logs protocol metadata on success.
fn connect_x_server(
    log: &mut VlcLogger,
    display: Option<&str>,
    server: Option<&XcbServerDescriptor>,
) -> Option<XcbConnection> {
    let mut conn = XcbConnection::connect(display, server);
    if conn.has_error() {
        log.error(format!(
            "cannot connect to X server ({})",
            display.unwrap_or("default")
        ));
        conn.disconnect();
        return None;
    }

    let setup = conn.setup().clone();
    log.debug(format!(
        "connected to X{}.{} server",
        setup.protocol_major_version, setup.protocol_minor_version
    ));
    log.debug(format!(" vendor : {}", setup.vendor));
    log.debug(format!(" version: {}", setup.release_number));
    Some(conn)
}

/// Finds the X screen whose root window matches `root`.
fn find_screen(log: &mut VlcLogger, conn: &XcbConnection, root: XcbWindow) -> Option<XcbScreen> {
    for screen in &conn.setup().roots {
        if screen.root == root {
            log.debug(format!("using screen 0x{root:x}"));
            return Some(screen.clone());
        }
    }
    log.error("window screen not found");
    None
}

/// Processes a single X11 event and returns `VLC_SUCCESS`.
fn process_event(log: &mut VlcLogger, ev: &XcbGenericEvent) -> i32 {
    match ev.event_type() {
        XCB_MAPPING_NOTIFY => {}
        _ => {
            log.debug(format!("unhandled event {}", ev.response_type));
        }
    }
    VLC_SUCCESS
}

/// Checks for an XCB error on `ck`, logging and returning the non-zero X11 error code if present.
///
/// Mirrors `vlc_xcb_error_Check` in `modules/video_output/xcb/events.h`.
pub fn vlc_xcb_error_check(
    log: &mut VlcLogger,
    conn: &mut XcbConnection,
    label: &str,
    ck: XcbVoidCookie,
) -> i32 {
    if let Some(err) = conn.request_check(ck) {
        let code = i32::from(err.error_code);
        log.error(format!("{label}: X11 error {code}"));
        debug_assert!(code != 0);
        return if code == 0 { VLC_EGENERIC } else { code };
    }
    VLC_SUCCESS
}

/// Upstream-named wrapper for [`vlc_xcb_error_check`].
#[allow(non_snake_case)]
pub fn vlc_xcb_error_Check(
    log: &mut VlcLogger,
    conn: &mut XcbConnection,
    label: &str,
    ck: XcbVoidCookie,
) -> i32 {
    vlc_xcb_error_check(log, conn, label, ck)
}

/// Allocates a parent XCB connection and resolves the matching screen for `wnd`.
///
/// Idiomatic Rust counterpart to [`vlc_xcb_parent_Create`].
pub fn vlc_xcb_parent_create(
    log: &mut VlcLogger,
    wnd: &VlcWindow,
) -> VlcResult<(XcbConnection, XcbScreen)> {
    if wnd.window_type != VlcWindowType::Xid {
        log.error("window not available");
        return Err(VlcError::Unsupported(String::from("window not available")));
    }

    let mut conn = connect_x_server(log, wnd.display_x11.as_deref(), wnd.server.as_ref())
        .ok_or_else(|| VlcError::Io(String::from("cannot connect to X server")))?;

    let root = match conn.get_geometry(wnd.handle_xid) {
        Some(geo) => geo.root,
        None => {
            log.error("window not valid");
            conn.disconnect();
            return Err(VlcError::InvalidArg(String::from("window not valid")));
        }
    };

    match find_screen(log, &conn, root) {
        Some(screen) => Ok((conn, screen)),
        None => {
            conn.disconnect();
            Err(VlcError::NotFound(String::from("window screen not found")))
        }
    }
}

/// Allocates a window for XCB-based output, connecting to the X server and resolving its screen.
///
/// Mirrors `vlc_xcb_parent_Create` in `modules/video_output/xcb/events.h`.
#[allow(non_snake_case)]
pub fn vlc_xcb_parent_Create(
    log: &mut VlcLogger,
    wnd: &VlcWindow,
    connp: &mut Option<XcbConnection>,
    screenp: &mut Option<XcbScreen>,
) -> i32 {
    *connp = None;
    *screenp = None;

    match vlc_xcb_parent_create(log, wnd) {
        Ok((conn, screen)) => {
            *connp = Some(conn);
            *screenp = Some(screen);
            VLC_SUCCESS
        }
        Err(VlcError::Unsupported(_)) => VLC_ENOTSUP,
        Err(_) => VLC_EGENERIC,
    }
}

/// Drains pending XCB events and checks connection health, returning the number of events handled.
///
/// Idiomatic Rust counterpart to [`vlc_xcb_Manage`].
pub fn vlc_xcb_manage(log: &mut VlcLogger, conn: &mut XcbConnection) -> VlcResult<usize> {
    let mut handled = 0usize;
    while let Some(ev) = conn.poll_for_event() {
        let _ = process_event(log, &ev);
        handled += 1;
    }

    if conn.has_error() {
        log.error("X server failure");
        return Err(VlcError::Io(String::from("X server failure")));
    }

    Ok(handled)
}

/// Processes queued XCB events on `conn` and reports any X server connection failure.
///
/// Mirrors `vlc_xcb_Manage` in `modules/video_output/xcb/events.h`.
#[allow(non_snake_case)]
pub fn vlc_xcb_Manage(log: &mut VlcLogger, conn: &mut XcbConnection) -> i32 {
    match vlc_xcb_manage(log, conn) {
        Ok(_) => VLC_SUCCESS,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_server() -> XcbServerDescriptor {
        let mut geometries = HashMap::new();
        geometries.insert(
            0x42,
            XcbWindowGeometry {
                root: 0x200,
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                border_width: 0,
                depth: 24,
            },
        );
        XcbServerDescriptor {
            setup: XcbSetup {
                protocol_major_version: 11,
                protocol_minor_version: 0,
                release_number: 12014000,
                vendor: String::from("The X.Org Foundation"),
                roots: vec![XcbScreen::new(0x100, 800, 600), XcbScreen::new(0x200, 1920, 1080)],
            },
            geometries,
            connection_error: false,
        }
    }

    #[test]
    fn cursor_none_and_error_check() {
        assert_eq!(XCB_CURSOR_NONE, 0);

        let mut log = VlcLogger::new();
        let mut conn = XcbConnection::connect(Some(":0"), Some(&sample_server()));
        let ok_cookie = XcbVoidCookie::new(1);
        assert_eq!(vlc_xcb_error_Check(&mut log, &mut conn, "CreateGC", ok_cookie), VLC_SUCCESS);
        assert!(log.entries().is_empty());

        let err_cookie = XcbVoidCookie::new(2);
        conn.record_cookie_error(
            err_cookie,
            XcbGenericError {
                response_type: 0,
                error_code: 9,
                sequence: 2,
                resource_id: 0x42,
                minor_code: 0,
                major_code: 55,
                full_sequence: 2,
            },
        );
        assert_eq!(vlc_xcb_error_Check(&mut log, &mut conn, "CreateGC", err_cookie), 9);
        assert_eq!(log.entries().len(), 1);
        assert_eq!(log.entries()[0].level, LogLevel::Error);
        assert_eq!(log.entries()[0].message, "CreateGC: X11 error 9");
    }

    #[test]
    fn parent_create_validates_window_type_and_server_availability() {
        let mut log = VlcLogger::new();
        let mut conn = None;
        let mut screen = None;

        let wayland_wnd = VlcWindow {
            window_type: VlcWindowType::Wayland,
            ..VlcWindow::default()
        };
        assert_eq!(
            vlc_xcb_parent_Create(&mut log, &wayland_wnd, &mut conn, &mut screen),
            VLC_ENOTSUP
        );
        assert!(conn.is_none());
        assert!(screen.is_none());
        assert_eq!(log.entries().last().map(|e| e.message.as_str()), Some("window not available"));

        let unreachable_wnd = VlcWindow::new_xid(Some(":99"), 0x42, None);
        assert_eq!(
            vlc_xcb_parent_Create(&mut log, &unreachable_wnd, &mut conn, &mut screen),
            VLC_EGENERIC
        );
        assert!(conn.is_none());
        assert!(screen.is_none());
        assert_eq!(
            log.entries().last().map(|e| e.message.as_str()),
            Some("cannot connect to X server (:99)")
        );
    }

    #[test]
    fn parent_create_resolves_matching_screen_and_rejects_bad_geometry() {
        let mut log = VlcLogger::new();
        let mut conn = None;
        let mut screen = None;

        let wnd = VlcWindow::new_xid(Some(":0"), 0x42, Some(sample_server()));
        assert_eq!(
            vlc_xcb_parent_Create(&mut log, &wnd, &mut conn, &mut screen),
            VLC_SUCCESS
        );
        assert!(conn.is_some());
        assert_eq!(screen.as_ref().map(|s| s.root), Some(0x200));
        assert_eq!(screen.as_ref().map(|s| (s.width_in_pixels, s.height_in_pixels)), Some((1920, 1080)));

        let invalid_wnd = VlcWindow::new_xid(Some(":0"), 0x999, Some(sample_server()));
        assert_eq!(
            vlc_xcb_parent_Create(&mut log, &invalid_wnd, &mut conn, &mut screen),
            VLC_EGENERIC
        );
        assert!(conn.is_none());
        assert!(screen.is_none());
        assert_eq!(log.entries().last().map(|e| e.message.as_str()), Some("window not valid"));
    }

    #[test]
    fn manage_drains_events_and_reports_server_failure() {
        let mut log = VlcLogger::new();
        let mut conn = XcbConnection::connect(Some(":0"), Some(&sample_server()));

        // High-bit SendEvent + XCB_MAPPING_NOTIFY should be silently consumed.
        conn.push_event(XcbGenericEvent::with_response_type(0x80 | XCB_MAPPING_NOTIFY));
        // Unhandled Expose-like event (12) should emit a debug log entry.
        conn.push_event(XcbGenericEvent::with_response_type(12));

        assert_eq!(vlc_xcb_Manage(&mut log, &mut conn), VLC_SUCCESS);
        assert!(conn.poll_for_event().is_none());
        assert_eq!(log.entries().len(), 1);
        assert_eq!(log.entries()[0].level, LogLevel::Debug);
        assert_eq!(log.entries()[0].message, "unhandled event 12");

        conn.set_error(true);
        assert_eq!(vlc_xcb_Manage(&mut log, &mut conn), VLC_EGENERIC);
        assert_eq!(log.entries().last().map(|e| e.message.as_str()), Some("X server failure"));
    }
}
