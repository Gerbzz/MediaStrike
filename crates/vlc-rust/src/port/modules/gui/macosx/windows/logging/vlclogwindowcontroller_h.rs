//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/logging/VLCLogWindowController.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/logging/VLCLogWindowController.h`
//! - Copyright (C) 2004-2013 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, Pierre d'Herbemont, Derk-Jan Hartman
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::io::Write;

/// Maximum number of log messages retained in the table view (`1_000_000`),
/// matching VLC's macOS log window buffer limit.
pub const MAX_LOG_MESSAGES: usize = 1_000_000;

/// Severity level corresponding to VLC core message types (`VLC_MSG_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LogMessageLevel {
    #[default]
    Info,
    Error,
    Warning,
    Debug,
}

impl LogMessageLevel {
    /// Returns the short label used when formatting log entries.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Debug => "debug",
        }
    }
}

impl fmt::Display for LogMessageLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pure-Rust representation of a log message displayed in `messageTable`
/// and managed by `arrayController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogMessageEntry {
    pub component: String,
    pub level: LogMessageLevel,
    pub message: String,
    pub full_message: String,
}

impl LogMessageEntry {
    /// Creates a new log message entry with an auto-formatted `full_message`.
    pub fn new(
        component: impl Into<String>,
        level: LogMessageLevel,
        message: impl Into<String>,
    ) -> Self {
        let component = component.into();
        let message = message.into();
        let full_message = if component.is_empty() {
            format!("[{}] {}", level, message)
        } else {
            format!("{} {}: {}", component, level, message)
        };
        Self {
            component,
            level,
            message,
            full_message,
        }
    }

    /// Creates an entry with an explicit pre-formatted `full_message`.
    pub fn with_full_message(
        component: impl Into<String>,
        level: LogMessageLevel,
        message: impl Into<String>,
        full_message: impl Into<String>,
    ) -> Self {
        Self {
            component: component.into(),
            level,
            message: message.into(),
            full_message: full_message.into(),
        }
    }
}

impl fmt::Display for LogMessageEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.full_message)
    }
}

/// Pure-Rust representation of `@property (assign) IBOutlet NSTableView *messageTable`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTableView {
    pub row_count: usize,
    pub reload_count: usize,
    pub scroll_to_end_count: usize,
}

impl NsTableView {
    /// Records a table reload with the current number of visible rows.
    pub fn reload_data(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Mirrors `[NSTableView scrollToEndOfDocument:]`.
    pub fn scroll_to_end_of_document(&mut self) {
        self.scroll_to_end_count = self.scroll_to_end_count.saturating_add(1);
    }
}

/// Pure-Rust representation of an `IBOutlet NSButton *` property.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsButton {
    pub title: String,
    pub accessibility_title: String,
    pub accessibility_label: String,
    pub tool_tip: String,
    pub enabled: bool,
    pub state_on: bool,
}

impl NsButton {
    /// Creates an enabled button with the specified title and accessibility metadata.
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        let title = title.into();
        let description = description.into();
        Self {
            title: title.clone(),
            accessibility_title: title,
            accessibility_label: description.clone(),
            tool_tip: description,
            enabled: true,
            state_on: false,
        }
    }
}

/// Pure-Rust representation of `@property (assign) IBOutlet NSView *detailView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    pub hidden: bool,
}

/// Pure-Rust representation of `@property (assign) IBOutlet NSSplitView *splitView`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsSplitView {
    pub detail_collapsed: bool,
}

impl NsSplitView {
    /// Mirrors `[NSSplitView isSubviewCollapsed:]` for the controller's `detailView`.
    pub fn is_subview_collapsed(&self, detail_view: Option<&NsView>) -> bool {
        self.detail_collapsed || detail_view.is_some_and(|view| view.hidden)
    }
}

/// Pure-Rust representation of `@property (assign) IBOutlet NSArrayController *arrayController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsArrayController {
    arranged_objects: Vec<LogMessageEntry>,
    selected_indices: Vec<usize>,
}

impl NsArrayController {
    /// Creates an empty array controller.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns all arranged log entries.
    pub fn arranged_objects(&self) -> &[LogMessageEntry] {
        &self.arranged_objects
    }

    /// Returns the number of arranged log entries.
    pub fn count(&self) -> usize {
        self.arranged_objects.len()
    }

    /// Returns `true` when no log entries are currently arranged.
    pub fn is_empty(&self) -> bool {
        self.arranged_objects.is_empty()
    }

    /// Appends buffered messages and trims oldest entries beyond `limit`.
    pub fn append_and_trim(&mut self, entries: Vec<LogMessageEntry>, limit: usize) {
        self.arranged_objects.extend(entries);
        if limit == 0 {
            self.arranged_objects.clear();
            self.selected_indices.clear();
            return;
        }
        if self.arranged_objects.len() > limit {
            let excess = self.arranged_objects.len() - limit;
            self.arranged_objects.drain(0..excess);
            self.selected_indices
                .retain_mut(|idx| match idx.checked_sub(excess) {
                    Some(shifted) => {
                        *idx = shifted;
                        true
                    }
                    None => false,
                });
        }
    }

    /// Removes all arranged entries and clears selection.
    pub fn clear(&mut self) {
        self.arranged_objects.clear();
        self.selected_indices.clear();
    }

    /// Sets the selected row indices, ignoring out-of-bounds indices.
    pub fn set_selected_indices(&mut self, indices: Vec<usize>) {
        let len = self.arranged_objects.len();
        self.selected_indices = indices.into_iter().filter(|&i| i < len).collect();
    }

    /// Returns references to the currently selected log entries.
    pub fn selected_objects(&self) -> Vec<&LogMessageEntry> {
        self.selected_indices
            .iter()
            .filter_map(|&idx| self.arranged_objects.get(idx))
            .collect()
    }
}

/// Interface contract corresponding to the `VLCLogWindowController`
/// Objective-C `@interface` in `VLCLogWindowController.h`.
pub trait VlcLogWindowInterface {
    /// Mirrors `- (IBAction)saveDebugLog:(id)sender`.
    fn save_debug_log(&self) -> String;

    /// Mirrors `- (IBAction)refreshLog:(id)sender`.
    fn refresh_log(&mut self);

    /// Mirrors `- (IBAction)clearLog:(id)sender`.
    fn clear_log(&mut self);
}

/// Pure-Rust port of `@interface VLCLogWindowController : NSWindowController`.
///
/// Mirrors every `IBOutlet` property and `IBAction` declared in
/// `VLCLogWindowController.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLogWindowController {
    /// Mirrors `@property (assign) IBOutlet NSTableView *messageTable`.
    pub message_table: Option<NsTableView>,
    /// Mirrors `@property (assign) IBOutlet NSButton *saveButton`.
    pub save_button: Option<NsButton>,
    /// Mirrors `@property (assign) IBOutlet NSButton *clearButton`.
    pub clear_button: Option<NsButton>,
    /// Mirrors `@property (assign) IBOutlet NSButton *refreshButton`.
    pub refresh_button: Option<NsButton>,
    /// Mirrors `@property (assign) IBOutlet NSButton *toggleDetailsButton`.
    pub toggle_details_button: Option<NsButton>,
    /// Mirrors `@property (assign) IBOutlet NSSplitView *splitView`.
    pub split_view: Option<NsSplitView>,
    /// Mirrors `@property (assign) IBOutlet NSView *detailView`.
    pub detail_view: Option<NsView>,
    /// Mirrors `@property (assign) IBOutlet NSArrayController *arrayController`.
    pub array_controller: Option<NsArrayController>,

    pending_buffer: Vec<LogMessageEntry>,
    max_messages: usize,
}

impl VlcLogWindowController {
    /// Creates a new `VlcLogWindowController` with unattached (`None`) outlets.
    pub fn new() -> Self {
        Self {
            message_table: None,
            save_button: None,
            clear_button: None,
            refresh_button: None,
            toggle_details_button: None,
            split_view: None,
            detail_view: None,
            array_controller: None,
            pending_buffer: Vec::new(),
            max_messages: MAX_LOG_MESSAGES,
        }
    }

    /// Creates a controller pre-wired with default AppKit-equivalent outlets.
    pub fn with_default_outlets() -> Self {
        Self {
            message_table: Some(NsTableView::default()),
            save_button: Some(NsButton::new(
                "Save log",
                "Save the debug log to a file",
            )),
            clear_button: Some(NsButton::new("Clear log", "Clear the log output")),
            refresh_button: Some(NsButton::new("Refresh log", "Refresh the log output")),
            toggle_details_button: Some(NsButton::new(
                "Toggle details",
                "Show/hide details about a log message",
            )),
            split_view: Some(NsSplitView::default()),
            detail_view: Some(NsView { hidden: false }),
            array_controller: Some(NsArrayController::new()),
            pending_buffer: Vec::new(),
            max_messages: MAX_LOG_MESSAGES,
        }
    }

    /// Configures the maximum number of retained messages (clamped to at least 1).
    pub fn set_max_messages(&mut self, limit: usize) -> VlcResult<()> {
        if limit == 0 {
            return Err(VlcError::InvalidArg(
                "max_messages must be greater than zero".to_string(),
            ));
        }
        self.max_messages = limit;
        Ok(())
    }

    /// Queues a log entry into the pending buffer until `refresh_log` flushes it.
    pub fn queue_message(&mut self, entry: LogMessageEntry) {
        self.pending_buffer.push(entry);
    }

    /// Returns the number of buffered messages waiting for refresh.
    pub fn pending_count(&self) -> usize {
        self.pending_buffer.len()
    }

    /// Returns the total number of displayed messages in `array_controller`.
    pub fn displayed_count(&self) -> usize {
        self.array_controller
            .as_ref()
            .map_or(0, NsArrayController::count)
    }

    /// Mirrors `- (IBAction)saveDebugLog:(id)sender` by formatting all displayed
    /// messages with `\r\n` line endings as done by VLC's Cocoa log exporter.
    pub fn save_debug_log(&self) -> String {
        let Some(ac) = self.array_controller.as_ref() else {
            return String::new();
        };
        let mut out = String::new();
        for entry in ac.arranged_objects() {
            out.push_str(&entry.full_message);
            out.push_str("\r\n");
        }
        out
    }

    /// Writes the formatted debug log payload into any `std::io::Write` sink.
    pub fn write_debug_log<W: Write>(&self, writer: &mut W) -> VlcResult<usize> {
        let payload = self.save_debug_log();
        writer
            .write_all(payload.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(payload.len())
    }

    /// Mirrors `- (IBAction)refreshLog:(id)sender`.
    ///
    /// Flushes `pending_buffer` into `array_controller`, enforces `max_messages`,
    /// reloads `message_table`, and scrolls `message_table` to the end.
    pub fn refresh_log(&mut self) {
        let buffered = std::mem::take(&mut self.pending_buffer);
        let ac = self
            .array_controller
            .get_or_insert_with(NsArrayController::new);
        ac.append_and_trim(buffered, self.max_messages);
        let row_count = ac.count();

        if let Some(table) = self.message_table.as_mut() {
            table.reload_data(row_count);
            table.scroll_to_end_of_document();
        }
    }

    /// Mirrors `- (IBAction)clearLog:(id)sender`.
    ///
    /// Clears both the pending buffer and displayed messages and reloads `message_table`.
    pub fn clear_log(&mut self) {
        self.pending_buffer.clear();
        if let Some(ac) = self.array_controller.as_mut() {
            ac.clear();
        }
        if let Some(table) = self.message_table.as_mut() {
            table.reload_data(0);
        }
    }

    /// Toggles visibility of `detail_view` and synchronizes `toggle_details_button`.
    pub fn toggle_details(&mut self) {
        let collapsed = self
            .split_view
            .as_ref()
            .is_some_and(|sv| sv.is_subview_collapsed(self.detail_view.as_ref()));

        let next_hidden = !collapsed;
        if let Some(detail) = self.detail_view.as_mut() {
            detail.hidden = next_hidden;
        }
        if let Some(split) = self.split_view.as_mut() {
            split.detail_collapsed = next_hidden;
        }
        if let Some(button) = self.toggle_details_button.as_mut() {
            button.state_on = !next_hidden;
        }
    }
}

impl VlcLogWindowInterface for VlcLogWindowController {
    fn save_debug_log(&self) -> String {
        VlcLogWindowController::save_debug_log(self)
    }

    fn refresh_log(&mut self) {
        VlcLogWindowController::refresh_log(self);
    }

    fn clear_log(&mut self) {
        VlcLogWindowController::clear_log(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_outlets_and_empty_state() {
        let unattached = VlcLogWindowController::new();
        assert!(unattached.message_table.is_none());
        assert!(unattached.save_button.is_none());
        assert!(unattached.clear_button.is_none());
        assert!(unattached.refresh_button.is_none());
        assert!(unattached.toggle_details_button.is_none());
        assert!(unattached.split_view.is_none());
        assert!(unattached.detail_view.is_none());
        assert!(unattached.array_controller.is_none());
        assert_eq!(unattached.displayed_count(), 0);

        let wired = VlcLogWindowController::with_default_outlets();
        assert!(wired.message_table.is_some());
        assert_eq!(
            wired.save_button.as_ref().map(|b| b.title.as_str()),
            Some("Save log")
        );
        assert_eq!(
            wired.clear_button.as_ref().map(|b| b.title.as_str()),
            Some("Clear log")
        );
        assert_eq!(
            wired.refresh_button.as_ref().map(|b| b.title.as_str()),
            Some("Refresh log")
        );
        assert_eq!(
            wired.toggle_details_button.as_ref().map(|b| b.title.as_str()),
            Some("Toggle details")
        );
    }

    #[test]
    fn refresh_log_flushes_buffer_trims_and_scrolls_table() {
        let mut ctrl = VlcLogWindowController::with_default_outlets();
        assert!(ctrl.set_max_messages(0).is_err());
        ctrl.set_max_messages(2).expect("non-zero limit is valid");

        ctrl.queue_message(LogMessageEntry::new(
            "core",
            LogMessageLevel::Debug,
            "first",
        ));
        ctrl.queue_message(LogMessageEntry::new(
            "demux",
            LogMessageLevel::Info,
            "second",
        ));
        ctrl.queue_message(LogMessageEntry::new(
            "audio",
            LogMessageLevel::Warning,
            "third",
        ));
        assert_eq!(ctrl.pending_count(), 3);

        VlcLogWindowInterface::refresh_log(&mut ctrl);

        assert_eq!(ctrl.pending_count(), 0);
        assert_eq!(ctrl.displayed_count(), 2);

        let table = ctrl.message_table.as_ref().expect("table outlet present");
        assert_eq!(table.row_count, 2);
        assert_eq!(table.reload_count, 1);
        assert_eq!(table.scroll_to_end_count, 1);

        let ac = ctrl
            .array_controller
            .as_ref()
            .expect("array controller present");
        assert_eq!(ac.arranged_objects()[0].message, "second");
        assert_eq!(ac.arranged_objects()[1].message, "third");
    }

    #[test]
    fn clear_log_removes_buffered_and_displayed_messages() {
        let mut ctrl = VlcLogWindowController::with_default_outlets();
        ctrl.queue_message(LogMessageEntry::new(
            "main",
            LogMessageLevel::Info,
            "started",
        ));
        ctrl.refresh_log();
        ctrl.queue_message(LogMessageEntry::new(
            "main",
            LogMessageLevel::Error,
            "pending",
        ));
        assert_eq!(ctrl.displayed_count(), 1);
        assert_eq!(ctrl.pending_count(), 1);

        VlcLogWindowInterface::clear_log(&mut ctrl);

        assert_eq!(ctrl.displayed_count(), 0);
        assert_eq!(ctrl.pending_count(), 0);
        let table = ctrl.message_table.as_ref().expect("table outlet present");
        assert_eq!(table.row_count, 0);
        assert_eq!(table.reload_count, 2);
    }

    #[test]
    fn save_debug_log_and_toggle_details_behave_faithfully() {
        let mut ctrl = VlcLogWindowController::with_default_outlets();
        ctrl.queue_message(LogMessageEntry::with_full_message(
            "vlc",
            LogMessageLevel::Info,
            "ok",
            "vlc info: ok",
        ));
        ctrl.queue_message(LogMessageEntry::with_full_message(
            "vlc",
            LogMessageLevel::Error,
            "fail",
            "vlc error: fail",
        ));
        ctrl.refresh_log();

        let exported = VlcLogWindowInterface::save_debug_log(&ctrl);
        assert_eq!(exported, "vlc info: ok\r\nvlc error: fail\r\n");

        let mut sink = Vec::new();
        let written = ctrl.write_debug_log(&mut sink).expect("write to Vec works");
        assert_eq!(written, exported.len());
        assert_eq!(sink, exported.as_bytes());

        ctrl.toggle_details();
        assert!(ctrl.detail_view.as_ref().is_some_and(|v| v.hidden));
        assert!(
            ctrl.toggle_details_button
                .as_ref()
                .is_some_and(|b| !b.state_on)
        );

        ctrl.toggle_details();
        assert!(ctrl.detail_view.as_ref().is_some_and(|v| !v.hidden));
        assert!(
            ctrl.toggle_details_button
                .as_ref()
                .is_some_and(|b| b.state_on)
        );
    }
}
