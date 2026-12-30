//! Pure-Rust port of `modules/gui/macosx/windows/VLCErrorWindowController.h`
//! from `videolan/vlc`.
//!
//! Upstream header provenance:
//! - File: `modules/gui/macosx/windows/VLCErrorWindowController.h`
//! - Copyright (C) 2017 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// A single error entry added via `VlcErrorWindowController::add_error`,
/// mirroring `- (void)addError:(NSString *)title withMsg:(NSString *)message`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorEntry {
    pub title: String,
    pub message: String,
}

impl ErrorEntry {
    /// Creates a new error entry from a title and message.
    pub fn new(title: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
        }
    }

    /// Formats the error as `"<title>\n<message>"`.
    pub fn formatted_text(&self) -> String {
        format!("{}\n{}", self.title, self.message)
    }
}

impl fmt::Display for ErrorEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.title, self.message)
    }
}

/// Pure-Rust representation of the `IBOutlet NSButton *cleanupButton` property
/// declared on `VLCErrorWindowController`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupButtonOutlet {
    pub title: String,
    pub enabled: bool,
}

impl Default for CleanupButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::from("Clean up"),
            enabled: true,
        }
    }
}

/// Pure-Rust representation of the `IBOutlet NSTableView *errorTable` property
/// declared on `VLCErrorWindowController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ErrorTableOutlet {
    pub row_count: usize,
    pub reload_count: usize,
}

impl ErrorTableOutlet {
    /// Records a table reload with the updated number of error rows.
    pub fn reload_data(&mut self, row_count: usize) {
        self.row_count = row_count;
        self.reload_count = self.reload_count.saturating_add(1);
    }
}

/// Interface contract corresponding to the `VLCErrorWindowController`
/// Objective-C `@interface` in `VLCErrorWindowController.h`.
pub trait VlcErrorWindowInterface {
    /// Mirrors `- (IBAction)cleanupTable:(id)sender`.
    fn cleanup_table(&mut self);

    /// Mirrors `- (void)addError:(NSString *)title withMsg:(NSString *)message`.
    fn add_error(&mut self, title: &str, message: &str);
}

/// Pure-Rust port of `@interface VLCErrorWindowController : NSWindowController`.
///
/// Holds the weak-style optional UI outlets (`cleanup_button` and `error_table`)
/// and manages the collected error entries displayed in the error window.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcErrorWindowController {
    /// Mirrors `@property (readwrite, weak) IBOutlet NSButton *cleanupButton`.
    pub cleanup_button: Option<CleanupButtonOutlet>,
    /// Mirrors `@property (readwrite, weak) IBOutlet NSTableView *errorTable`.
    pub error_table: Option<ErrorTableOutlet>,
    errors: Vec<ErrorEntry>,
}

impl VlcErrorWindowController {
    /// Creates a new `VlcErrorWindowController` with empty outlets and no errors.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a controller pre-wired with default `cleanup_button` and
    /// `error_table` outlets.
    pub fn with_default_outlets() -> Self {
        Self {
            cleanup_button: Some(CleanupButtonOutlet::default()),
            error_table: Some(ErrorTableOutlet::default()),
            errors: Vec::new(),
        }
    }

    /// Sets or clears the `cleanup_button` outlet (`readwrite, weak`).
    pub fn set_cleanup_button(&mut self, button: Option<CleanupButtonOutlet>) {
        self.cleanup_button = button;
    }

    /// Sets or clears the `error_table` outlet (`readwrite, weak`).
    pub fn set_error_table(&mut self, table: Option<ErrorTableOutlet>) {
        self.error_table = table;
        if let Some(tbl) = self.error_table.as_mut() {
            tbl.row_count = self.errors.len();
        }
    }

    /// Mirrors `- (IBAction)cleanupTable:(id)sender`.
    ///
    /// Clears all recorded errors and reloads the `error_table` outlet if attached.
    pub fn cleanup_table(&mut self) {
        self.errors.clear();
        if let Some(table) = self.error_table.as_mut() {
            table.reload_data(0);
        }
    }

    /// Mirrors `- (void)addError:(NSString *)title withMsg:(NSString *)message`.
    ///
    /// Appends a new error entry and reloads the `error_table` outlet if attached.
    pub fn add_error(&mut self, title: impl Into<String>, message: impl Into<String>) {
        self.errors.push(ErrorEntry::new(title, message));
        let count = self.errors.len();
        if let Some(table) = self.error_table.as_mut() {
            table.reload_data(count);
        }
    }

    /// Returns all currently stored error entries.
    pub fn errors(&self) -> &[ErrorEntry] {
        &self.errors
    }

    /// Returns the number of currently stored error entries.
    pub fn error_count(&self) -> usize {
        self.errors.len()
    }

    /// Returns `true` if there are no stored error entries.
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }
}

impl VlcErrorWindowInterface for VlcErrorWindowController {
    fn cleanup_table(&mut self) {
        VlcErrorWindowController::cleanup_table(self);
    }

    fn add_error(&mut self, title: &str, message: &str) {
        VlcErrorWindowController::add_error(self, title, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_error_updates_entries_and_reloads_table() {
        let mut controller = VlcErrorWindowController::with_default_outlets();
        assert!(controller.is_empty());

        controller.add_error("Playback Error", "Unable to open input");
        controller.add_error("Codec Warning", "Unsupported audio track");

        assert_eq!(controller.error_count(), 2);
        assert_eq!(
            controller.errors()[0],
            ErrorEntry::new("Playback Error", "Unable to open input")
        );
        assert_eq!(
            controller.errors()[0].formatted_text(),
            "Playback Error\nUnable to open input"
        );

        let table = controller.error_table.as_ref().expect("table outlet present");
        assert_eq!(table.row_count, 2);
        assert_eq!(table.reload_count, 2);
    }

    #[test]
    fn cleanup_table_clears_errors_and_reloads_table() {
        let mut controller = VlcErrorWindowController::with_default_outlets();
        controller.add_error("Network Error", "Connection timed out");
        assert_eq!(controller.error_count(), 1);

        controller.cleanup_table();

        assert!(controller.is_empty());
        assert_eq!(controller.error_count(), 0);
        let table = controller.error_table.as_ref().expect("table outlet present");
        assert_eq!(table.row_count, 0);
        assert_eq!(table.reload_count, 2);
    }

    #[test]
    fn outlets_are_optional_and_interface_trait_delegates() {
        let mut controller = VlcErrorWindowController::new();
        assert!(controller.cleanup_button.is_none());
        assert!(controller.error_table.is_none());

        VlcErrorWindowInterface::add_error(&mut controller, "Title", "Message");
        assert_eq!(controller.error_count(), 1);

        controller.set_cleanup_button(Some(CleanupButtonOutlet::default()));
        controller.set_error_table(Some(ErrorTableOutlet::default()));
        assert_eq!(
            controller.error_table.as_ref().map(|t| t.row_count),
            Some(1)
        );

        VlcErrorWindowInterface::cleanup_table(&mut controller);
        assert!(controller.is_empty());
    }
}
