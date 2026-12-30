//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/logging/VLCLogWindowController.m`.
//!
//! Copyright (C) 2004-2013 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne, Pierre d'Herbemont, Derk-Jan Hartman
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU General Public License for more details.

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use crate::prelude::*;

/// Nib name passed to `initWithWindowNibName:`.
pub const LOG_WINDOW_NIB_NAME: &str = "LogMessageWindow";

/// Localized window title set in `windowDidLoad`.
pub const LOG_WINDOW_TITLE: &str = "Messages";

/// Initial capacity for `messagesArray` in `-init`.
pub const INITIAL_MESSAGES_CAPACITY: usize = 500;

/// Initial capacity for `messageBuffer` in `-init`.
pub const INITIAL_BUFFER_CAPACITY: usize = 100;

/// Refresh timer interval in seconds (`0.3`s in `-showWindow:`).
pub const REFRESH_TIMER_INTERVAL_SECS: f64 = 0.3;

/// Refresh timer interval expressed as a `VlcTick` (300 ms).
pub const REFRESH_TIMER_INTERVAL: VlcTick = vlc_tick_from_ms(300);

/// Maximum number of log entries retained in `messagesArray` (`1_000_000`).
pub const MESSAGE_ARRAY_LIMIT: usize = 1_000_000;

/// Allowed file extension for the save panel.
pub const SAVE_LOG_FILE_EXTENSION: &str = "txt";

/// Button metadata constants configured in `windowDidLoad`.
pub const SAVE_BUTTON_TITLE: &str = "Save log";
pub const SAVE_BUTTON_DESCRIPTION: &str = "Save the debug log to a file";
pub const REFRESH_BUTTON_TITLE: &str = "Refresh log";
pub const REFRESH_BUTTON_DESCRIPTION: &str = "Refresh the log output";
pub const CLEAR_BUTTON_TITLE: &str = "Clear log";
pub const CLEAR_BUTTON_DESCRIPTION: &str = "Clear the log output";
pub const TOGGLE_DETAILS_BUTTON_TITLE: &str = "Toggle details";
pub const TOGGLE_DETAILS_BUTTON_DESCRIPTION: &str = "Show/hide details about a log message";

/// Core VLC log severity values (`VLC_MSG_*` from `vlc_messages.h`).
pub const VLC_MSG_INFO: i32 = 0;
pub const VLC_MSG_ERR: i32 = 1;
pub const VLC_MSG_WARN: i32 = 2;
pub const VLC_MSG_DBG: i32 = 3;

/// Log message severity category matching `enum vlc_log_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlcLogType {
    Info = VLC_MSG_INFO,
    Err = VLC_MSG_ERR,
    Warn = VLC_MSG_WARN,
    Dbg = VLC_MSG_DBG,
}

impl VlcLogType {
    /// Converts a raw `int` VLC message type into a typed `VlcLogType`.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            VLC_MSG_INFO => Some(Self::Info),
            VLC_MSG_ERR => Some(Self::Err),
            VLC_MSG_WARN => Some(Self::Warn),
            VLC_MSG_DBG => Some(Self::Dbg),
            _ => None,
        }
    }

    /// Returns the raw `VLC_MSG_*` integer value.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Returns the human-readable type name used in `VLCLogMessage`.
    pub const fn type_name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Err => "error",
            Self::Warn => "warning",
            Self::Dbg => "debug",
        }
    }
}

/// Calibrated RGBA color corresponding to `NSColor colorWithCalibratedRed:green:blue:alpha:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CalibratedRgba {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl CalibratedRgba {
    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// Returns the calibrated table row background color for a `VlcLogType`,
/// matching `tableView:didAddRowView:forRow:`.
pub const fn row_background_color(msg_type: VlcLogType) -> CalibratedRgba {
    match msg_type {
        VlcLogType::Info => CalibratedRgba::new(0.65, 0.91, 1.0, 0.7),
        VlcLogType::Err => CalibratedRgba::new(1.0, 0.49, 0.45, 0.5),
        VlcLogType::Warn => CalibratedRgba::new(1.0, 0.88, 0.45, 0.7),
        VlcLogType::Dbg => CalibratedRgba::new(0.96, 0.96, 0.96, 0.5),
    }
}

/// Looks up the row background color for a raw `VLC_MSG_*` integer.
pub const fn row_background_color_for_raw(raw_type: i32) -> Option<CalibratedRgba> {
    match VlcLogType::from_raw(raw_type) {
        Some(kind) => Some(row_background_color(kind)),
        None => None,
    }
}

/// Metadata supplied by LibVLC core to `MsgCallback` (`vlc_log_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLogInfo {
    pub object_id: usize,
    pub object_type: String,
    pub module: String,
    pub header: Option<String>,
    pub file: String,
    pub line: i32,
    pub func: String,
    pub tid: u64,
}

/// Immutable log record mirroring `VLCLogMessage`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogMessage {
    pub msg_type: i32,
    pub message: String,
    pub component: String,
    pub function: String,
    pub location: String,
}

impl VlcLogMessage {
    /// Constructs a log message from formatted text, severity type, and `VlcLogInfo`.
    /// Returns `None` if `info.module` is empty (mirroring `!info || !info->psz_module`).
    pub fn new(message: impl Into<String>, msg_type: i32, info: &VlcLogInfo) -> Option<Self> {
        if info.module.is_empty() {
            return None;
        }
        Some(Self {
            msg_type,
            message: message.into(),
            component: info.module.clone(),
            function: info.func.clone(),
            location: format!("{}:{}", info.file, info.line),
        })
    }

    /// Returns the severity label (`"info"`, `"error"`, `"warning"`, `"debug"`, or `"unknown"`).
    pub fn type_name(&self) -> &'static str {
        match VlcLogType::from_raw(self.msg_type) {
            Some(kind) => kind.type_name(),
            None => "unknown",
        }
    }

    /// Formats the full log line (`"<component> <typeName>: <message>"`).
    pub fn full_message(&self) -> String {
        format!("{} {}: {}", self.component, self.type_name(), self.message)
    }

    /// Returns the row highlight color for this message's severity, if known.
    pub fn row_color(&self) -> Option<CalibratedRgba> {
        row_background_color_for_raw(self.msg_type)
    }
}

/// Accessibility, tooltip, and toggle state for an AppKit `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonControlState {
    pub accessibility_title: String,
    pub accessibility_label: String,
    pub tool_tip: String,
    pub is_on: bool,
}

impl ButtonControlState {
    fn configure(&mut self, title: &str, description: &str) {
        self.accessibility_title = title.to_string();
        self.accessibility_label = description.to_string();
        self.tool_tip = description.to_string();
    }
}

/// Refresh timer descriptor mirroring `NSTimer` setup in `-showWindow:` / `-windowWillClose:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RefreshTimerState {
    pub active: bool,
    pub interval_secs: f64,
    pub interval_ticks: VlcTick,
    pub repeats: bool,
}

impl Default for RefreshTimerState {
    fn default() -> Self {
        Self {
            active: false,
            interval_secs: REFRESH_TIMER_INTERVAL_SECS,
            interval_ticks: REFRESH_TIMER_INTERVAL,
            repeats: true,
        }
    }
}

/// Logger subscription state mirroring `vlc_LogSet(..., &log_ops, self)` and `vlc_LogSet(..., NULL, NULL)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LoggerSubscriptionState {
    pub subscribed: bool,
    pub subscription_epoch: u64,
}

impl LoggerSubscriptionState {
    fn register(&mut self) {
        self.subscribed = true;
        self.subscription_epoch = self.subscription_epoch.saturating_add(1);
    }

    fn unregister(&mut self) {
        self.subscribed = false;
    }
}

/// UI actions validated by `validateUserInterfaceItem:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UserInterfaceAction {
    Copy,
    SaveDebugLog,
    ClearLog,
    RefreshLog,
    ToggleDetails,
    Other,
}

/// Observable window and outlet state of `VLCLogWindowController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogWindowUiState {
    pub nib_name: String,
    pub title: String,
    pub excluded_from_windows_menu: bool,
    pub is_loaded: bool,
    pub is_visible: bool,
    pub split_view_collapsed: bool,
    pub detail_view_hidden: bool,
    pub scrolled_to_end_count: usize,
    pub kvo_will_change_count: usize,
    pub kvo_did_change_count: usize,
    pub save_button: ButtonControlState,
    pub refresh_button: ButtonControlState,
    pub clear_button: ButtonControlState,
    pub toggle_details_button: ButtonControlState,
}

impl Default for LogWindowUiState {
    fn default() -> Self {
        Self {
            nib_name: LOG_WINDOW_NIB_NAME.to_string(),
            title: String::new(),
            excluded_from_windows_menu: false,
            is_loaded: false,
            is_visible: false,
            split_view_collapsed: false,
            detail_view_hidden: false,
            scrolled_to_end_count: 0,
            kvo_will_change_count: 0,
            kvo_did_change_count: 0,
            save_button: ButtonControlState::default(),
            refresh_button: ButtonControlState::default(),
            clear_button: ButtonControlState::default(),
            toggle_details_button: ButtonControlState {
                is_on: true,
                ..ButtonControlState::default()
            },
        }
    }
}

/// Pure-Rust controller porting `VLCLogWindowController`.
///
/// `message_buffer` is guarded by a `Mutex` so background threads can call
/// [`VlcLogWindowController::add_message`] or [`VlcLogWindowController::msg_callback`]
/// safely, while the UI thread drains buffered messages into `messages_array`
/// on refresh ticks or explicit refresh actions.
#[derive(Debug)]
pub struct VlcLogWindowController {
    messages_array: Vec<VlcLogMessage>,
    message_buffer: Mutex<Vec<VlcLogMessage>>,
    message_limit: usize,
    ui: LogWindowUiState,
    refresh_timer: RefreshTimerState,
    logger: LoggerSubscriptionState,
}

impl Default for VlcLogWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for VlcLogWindowController {
    /// Mirrors `-dealloc`: unregisters the core logger callback if active.
    fn drop(&mut self) {
        self.logger.unregister();
        self.refresh_timer.active = false;
    }
}

impl VlcLogWindowController {
    /// Initializes a new controller matching `-init`.
    pub fn new() -> Self {
        Self::with_message_limit(MESSAGE_ARRAY_LIMIT)
    }

    /// Initializes a controller with a custom maximum retained row limit.
    pub fn with_message_limit(message_limit: usize) -> Self {
        Self {
            messages_array: Vec::with_capacity(INITIAL_MESSAGES_CAPACITY),
            message_buffer: Mutex::new(Vec::with_capacity(INITIAL_BUFFER_CAPACITY)),
            message_limit,
            ui: LogWindowUiState::default(),
            refresh_timer: RefreshTimerState::default(),
            logger: LoggerSubscriptionState::default(),
        }
    }

    /// Returns the currently displayed messages (`messagesArray`).
    pub fn messages(&self) -> &[VlcLogMessage] {
        &self.messages_array
    }

    /// Returns the number of messages currently queued in `messageBuffer`.
    pub fn buffered_count(&self) -> usize {
        self.with_buffer(|buf| buf.len())
    }

    /// Returns the current UI state snapshot.
    pub fn ui_state(&self) -> &LogWindowUiState {
        &self.ui
    }

    /// Returns the current refresh timer state.
    pub fn refresh_timer_state(&self) -> RefreshTimerState {
        self.refresh_timer
    }

    /// Returns the current logger subscription state.
    pub fn logger_state(&self) -> LoggerSubscriptionState {
        self.logger
    }

    /// Core callback equivalent to `MsgCallback`.
    ///
    /// Constructs a [`VlcLogMessage`] from `(msg_type, info, formatted_msg)`
    /// and pushes it into the thread-safe `messageBuffer`.
    pub fn msg_callback(&self, msg_type: i32, info: &VlcLogInfo, formatted_msg: &str) {
        let message = VlcLogMessage::new(formatted_msg, msg_type, info);
        self.add_message(message);
    }

    /// Configures window properties and button accessibility metadata (`-windowDidLoad`).
    pub fn window_did_load(&mut self) {
        self.ui.excluded_from_windows_menu = true;
        self.ui.title = LOG_WINDOW_TITLE.to_string();
        self.ui.is_loaded = true;

        self.ui
            .save_button
            .configure(SAVE_BUTTON_TITLE, SAVE_BUTTON_DESCRIPTION);
        self.ui
            .refresh_button
            .configure(REFRESH_BUTTON_TITLE, REFRESH_BUTTON_DESCRIPTION);
        self.ui
            .clear_button
            .configure(CLEAR_BUTTON_TITLE, CLEAR_BUTTON_DESCRIPTION);
        self.ui
            .toggle_details_button
            .configure(TOGGLE_DETAILS_BUTTON_TITLE, TOGGLE_DETAILS_BUTTON_DESCRIPTION);
    }

    /// Shows the log window (`-showWindow:`).
    ///
    /// If the window was not already visible, subscribes to LibVLCCore logs and
    /// activates the 0.3s repeating refresh timer. Returns `true` if a new
    /// subscription and timer were started, or `false` if already visible.
    pub fn show_window(&mut self) -> bool {
        if self.ui.is_visible {
            return false;
        }
        if !self.ui.is_loaded {
            self.window_did_load();
        }
        self.logger.register();
        self.refresh_timer = RefreshTimerState {
            active: true,
            interval_secs: REFRESH_TIMER_INTERVAL_SECS,
            interval_ticks: REFRESH_TIMER_INTERVAL,
            repeats: true,
        };
        self.ui.is_visible = true;
        true
    }

    /// Handles window closing (`-windowWillClose:`).
    ///
    /// Unsubscribes from LibVLCCore messages, clears both `messageBuffer` and
    /// `messagesArray`, and invalidates the refresh timer.
    pub fn window_will_close(&mut self) {
        self.logger.unregister();
        self.clear_message_buffer();
        self.clear_message_table();
        self.refresh_timer.active = false;
        self.ui.is_visible = false;
    }

    /// Resolves the row background color for `tableView:didAddRowView:forRow:`.
    pub fn table_view_did_add_row_color(&self, row: usize) -> Option<CalibratedRgba> {
        self.messages_array
            .get(row)
            .and_then(VlcLogMessage::row_color)
    }

    /// Updates `toggleDetailsButton` state when the split view resizes (`-splitViewDidResizeSubviews:`).
    pub fn split_view_did_resize_subviews(&mut self, detail_view_collapsed: bool) {
        self.ui.split_view_collapsed = detail_view_collapsed;
        self.ui.detail_view_hidden = detail_view_collapsed;
        self.ui.toggle_details_button.is_on = !detail_view_collapsed;
    }

    /// Computes the default save dialog filename (`"VLC Debug Log (<version>).txt"`).
    pub fn default_save_filename(version_message: &str) -> String {
        format!(
            "VLC Debug Log ({version_message}).{SAVE_LOG_FILE_EXTENSION}"
        )
    }

    /// Formats all displayed messages with CRLF (`\r\n`) line endings,
    /// matching the string built in `-saveDebugLog:`.
    pub fn format_debug_log(&self) -> String {
        let mut out = String::new();
        for message in &self.messages_array {
            out.push_str(&message.full_message());
            out.push_str("\r\n");
        }
        out
    }

    /// Writes the formatted debug log as UTF-8 to `path` (`-saveDebugLog:`),
    /// returning the number of bytes written.
    pub fn save_debug_log_to_path(&self, path: &Path) -> VlcResult<usize> {
        let content = self.format_debug_log();
        let bytes = content.as_bytes();
        fs::write(path, bytes)
            .map_err(|err| VlcError::Io(format!("Error while saving the debug log: {err}")))?;
        Ok(bytes.len())
    }

    /// Clears buffered and displayed logs and re-registers the logger (`-clearLog:`)
    /// so a fresh log header is emitted by LibVLCCore.
    pub fn clear_log(&mut self) {
        self.logger.unregister();
        self.clear_message_buffer();
        self.clear_message_table();
        self.logger.register();
    }

    /// Flushes buffered messages into the table and scrolls to the end (`-refreshLog:`).
    pub fn refresh_log(&mut self) {
        self.append_message_buffer();
        self.ui.scrolled_to_end_count = self.ui.scrolled_to_end_count.saturating_add(1);
    }

    /// Toggles visibility of the detail pane (`-toggleDetails:`).
    pub fn toggle_details(&mut self) {
        if self.ui.split_view_collapsed || self.ui.detail_view_hidden {
            self.ui.detail_view_hidden = false;
            self.ui.split_view_collapsed = false;
            self.ui.toggle_details_button.is_on = true;
        } else {
            self.ui.detail_view_hidden = true;
            self.ui.split_view_collapsed = true;
            self.ui.toggle_details_button.is_on = false;
        }
    }

    /// Collects the full messages of selected rows for the pasteboard (`-copy:`).
    pub fn copy_selected_messages(&self, selected_rows: &[usize]) -> Vec<String> {
        selected_rows
            .iter()
            .filter_map(|&idx| self.messages_array.get(idx).map(VlcLogMessage::full_message))
            .collect()
    }

    /// Validates a UI menu/toolbar item (`-validateUserInterfaceItem:`).
    pub fn validate_user_interface_item(
        &self,
        action: UserInterfaceAction,
        selected_rows: &[usize],
    ) -> bool {
        match action {
            UserInterfaceAction::Copy => selected_rows
                .iter()
                .any(|&idx| idx < self.messages_array.len()),
            UserInterfaceAction::SaveDebugLog
            | UserInterfaceAction::ClearLog
            | UserInterfaceAction::RefreshLog
            | UserInterfaceAction::ToggleDetails
            | UserInterfaceAction::Other => true,
        }
    }

    /// Appends a message to the thread-safe `messageBuffer` (`-addMessage:`).
    ///
    /// Passing `None` is a no-op, matching `if (!message) return;`.
    pub fn add_message(&self, message: Option<VlcLogMessage>) {
        let Some(msg) = message else {
            return;
        };
        self.with_buffer(|buf| buf.push(msg));
    }

    /// Clears `messageBuffer` (`-clearMessageBuffer`).
    pub fn clear_message_buffer(&self) {
        self.with_buffer(|buf| buf.clear());
    }

    /// Clears `messagesArray` while emitting KVO change brackets (`-clearMessageTable`).
    pub fn clear_message_table(&mut self) {
        self.ui.kvo_will_change_count = self.ui.kvo_will_change_count.saturating_add(1);
        self.messages_array.clear();
        self.ui.kvo_did_change_count = self.ui.kvo_did_change_count.saturating_add(1);
    }

    /// Drains `messageBuffer` into `messagesArray`, enforces the retention limit,
    /// and emits KVO change brackets (`-appendMessageBuffer`).
    pub fn append_message_buffer(&mut self) {
        self.ui.kvo_will_change_count = self.ui.kvo_will_change_count.saturating_add(1);

        let drained: Vec<VlcLogMessage> = self.with_buffer(|buf| buf.drain(..).collect());
        self.messages_array.extend(drained);

        if self.messages_array.len() > self.message_limit {
            let excess = self.messages_array.len() - self.message_limit;
            self.messages_array.drain(0..excess);
        }

        self.ui.kvo_did_change_count = self.ui.kvo_did_change_count.saturating_add(1);
    }

    fn with_buffer<R>(&self, f: impl FnOnce(&mut Vec<VlcLogMessage>) -> R) -> R {
        let mut guard = match self.message_buffer.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        f(&mut guard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_info(module: &str) -> VlcLogInfo {
        VlcLogInfo {
            object_id: 42,
            object_type: "intf".to_string(),
            module: module.to_string(),
            header: None,
            file: "VLCMain.m".to_string(),
            line: 120,
            func: "applicationDidFinishLaunching:".to_string(),
            tid: 1,
        }
    }

    #[test]
    fn lifecycle_and_button_metadata() {
        let mut ctrl = VlcLogWindowController::new();
        assert!(!ctrl.ui_state().is_visible);
        assert!(!ctrl.logger_state().subscribed);

        assert!(ctrl.show_window());
        assert!(ctrl.ui_state().is_loaded);
        assert!(ctrl.ui_state().is_visible);
        assert!(ctrl.ui_state().excluded_from_windows_menu);
        assert_eq!(ctrl.ui_state().title, LOG_WINDOW_TITLE);
        assert_eq!(ctrl.ui_state().save_button.accessibility_title, SAVE_BUTTON_TITLE);
        assert!(ctrl.logger_state().subscribed);
        assert_eq!(ctrl.logger_state().subscription_epoch, 1);
        assert!(ctrl.refresh_timer_state().active);
        assert_eq!(ctrl.refresh_timer_state().interval_ticks, vlc_tick_from_ms(300));

        // Calling show_window while already visible does not re-register.
        assert!(!ctrl.show_window());
        assert_eq!(ctrl.logger_state().subscription_epoch, 1);

        ctrl.msg_callback(VLC_MSG_INFO, &sample_info("macosx"), "started");
        ctrl.refresh_log();
        assert_eq!(ctrl.messages().len(), 1);

        ctrl.window_will_close();
        assert!(!ctrl.ui_state().is_visible);
        assert!(!ctrl.logger_state().subscribed);
        assert!(!ctrl.refresh_timer_state().active);
        assert!(ctrl.messages().is_empty());
        assert_eq!(ctrl.buffered_count(), 0);
    }

    #[test]
    fn buffering_limit_and_clear_log() {
        let mut ctrl = VlcLogWindowController::with_message_limit(3);
        ctrl.show_window();
        let info = sample_info("core");

        for i in 0..5 {
            ctrl.msg_callback(VLC_MSG_DBG, &info, &format!("msg {i}"));
        }
        // None message is ignored.
        ctrl.add_message(None);
        assert_eq!(ctrl.buffered_count(), 5);
        assert!(ctrl.messages().is_empty());

        ctrl.refresh_log();
        assert_eq!(ctrl.buffered_count(), 0);
        assert_eq!(ctrl.messages().len(), 3);
        assert_eq!(ctrl.messages()[0].message, "msg 2");
        assert_eq!(ctrl.messages()[2].message, "msg 4");
        assert_eq!(ctrl.ui_state().scrolled_to_end_count, 1);
        assert_eq!(ctrl.ui_state().kvo_will_change_count, 1);
        assert_eq!(ctrl.ui_state().kvo_did_change_count, 1);

        // clear_log resets messages and bumps logger subscription epoch.
        ctrl.clear_log();
        assert!(ctrl.messages().is_empty());
        assert!(ctrl.logger_state().subscribed);
        assert_eq!(ctrl.logger_state().subscription_epoch, 2);
    }

    #[test]
    fn row_colors_formatting_and_ui_validation() {
        let mut ctrl = VlcLogWindowController::new();
        let info = sample_info("avcodec");

        ctrl.msg_callback(VLC_MSG_INFO, &info, "info text");
        ctrl.msg_callback(VLC_MSG_ERR, &info, "err text");
        ctrl.msg_callback(VLC_MSG_WARN, &info, "warn text");
        ctrl.msg_callback(VLC_MSG_DBG, &info, "dbg text");
        ctrl.append_message_buffer();

        assert_eq!(
            ctrl.table_view_did_add_row_color(0),
            Some(CalibratedRgba::new(0.65, 0.91, 1.0, 0.7))
        );
        assert_eq!(
            ctrl.table_view_did_add_row_color(1),
            Some(CalibratedRgba::new(1.0, 0.49, 0.45, 0.5))
        );
        assert_eq!(
            ctrl.table_view_did_add_row_color(2),
            Some(CalibratedRgba::new(1.0, 0.88, 0.45, 0.7))
        );
        assert_eq!(
            ctrl.table_view_did_add_row_color(3),
            Some(CalibratedRgba::new(0.96, 0.96, 0.96, 0.5))
        );
        assert_eq!(ctrl.table_view_did_add_row_color(99), None);

        assert!(!ctrl.validate_user_interface_item(UserInterfaceAction::Copy, &[]));
        assert!(ctrl.validate_user_interface_item(UserInterfaceAction::Copy, &[1]));
        assert!(ctrl.validate_user_interface_item(UserInterfaceAction::Other, &[]));

        let copied = ctrl.copy_selected_messages(&[0, 2]);
        assert_eq!(
            copied,
            vec![
                "avcodec info: info text".to_string(),
                "avcodec warning: warn text".to_string()
            ]
        );

        assert_eq!(
            VlcLogWindowController::default_save_filename("4.0.0-dev"),
            "VLC Debug Log (4.0.0-dev).txt"
        );
        let formatted = ctrl.format_debug_log();
        assert!(formatted.contains("avcodec error: err text\r\n"));

        ctrl.split_view_did_resize_subviews(true);
        assert!(!ctrl.ui_state().toggle_details_button.is_on);
        ctrl.toggle_details();
        assert!(ctrl.ui_state().toggle_details_button.is_on);
        assert!(!ctrl.ui_state().detail_view_hidden);
    }
}
