//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/podcast/podcast_configuration.hpp`.
//!
//! Preserves upstream `videolan/vlc` GPL-2.0-or-later / LGPL-2.1-or-later provenance
//! (originally authored by Antoine Cellerier `<dionoea at videolan dot org>`,
//! Copyright (C) 2007 the VideoLAN team).

use crate::prelude::*;

/// Header guard constant mirroring `#define QVLC_PODCAST_CONFIGURATION_DIALOG_H_ 1`.
pub const QVLC_PODCAST_CONFIGURATION_DIALOG_H_: i32 = 1;

/// VLC configuration key storing pipe-delimited podcast feed URLs (`"podcast-urls"`).
pub const PODCAST_URLS_CONFIG_KEY: &str = "podcast-urls";

/// Delimiter separating podcast URLs in the `"podcast-urls"` configuration value.
pub const PODCAST_URLS_SEPARATOR: char = '|';

/// Default width in logical pixels from `podcast_configuration.ui`.
pub const PODCAST_DIALOG_DEFAULT_WIDTH: u32 = 547;

/// Default height in logical pixels from `podcast_configuration.ui`.
pub const PODCAST_DIALOG_DEFAULT_HEIGHT: u32 = 330;

/// Drag-and-drop mode mirroring `QAbstractItemView::DragDropMode` used by `podcastList`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DragDropMode {
    NoDragDrop,
    DragOnly,
    DropOnly,
    DragDrop,
    #[default]
    InternalMove,
}

/// Button role mirroring `QDialogButtonBox::ButtonRole`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogButtonRole {
    AcceptRole,
    RejectRole,
}

/// Qt interface context handle mirroring `qt_intf_t` state accessed by [`PodcastConfigDialog`].
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntf {
    pub opacity: f32,
    pub podcast_urls: Option<String>,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            podcast_urls: None,
        }
    }
}

/// Base dialog state mirroring `QVLCDialog` (`widgets/native/qvlcframe.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct QVlcDialog {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub opacity: f32,
    pub visible: bool,
    pub accepted: bool,
    pub rejected: bool,
}

impl Default for QVlcDialog {
    fn default() -> Self {
        Self {
            title: "Podcast Configuration".to_string(),
            width: PODCAST_DIALOG_DEFAULT_WIDTH,
            height: PODCAST_DIALOG_DEFAULT_HEIGHT,
            opacity: 1.0,
            visible: false,
            accepted: false,
            rejected: false,
        }
    }
}

impl QVlcDialog {
    /// Creates a `QVLCDialog` bound to `intf`.
    pub fn new(intf: &QtIntf) -> Self {
        Self {
            opacity: intf.opacity.clamp(0.0, 1.0),
            ..Self::default()
        }
    }

    /// Shows the dialog (`QWidget::show`).
    pub fn show(&mut self) {
        self.visible = true;
    }

    /// Closes the dialog (`QWidget::close`).
    pub fn close(&mut self) {
        self.visible = false;
    }
}

/// Pure-Rust representation of a `QPushButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QPushButton {
    pub text: String,
    pub tooltip: String,
    pub enabled: bool,
}

impl QPushButton {
    /// Creates an enabled push button with label text.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            tooltip: String::new(),
            enabled: true,
        }
    }

    /// Updates the button tooltip (`QWidget::setToolTip`).
    pub fn set_tool_tip(&mut self, tooltip: impl Into<String>) {
        self.tooltip = tooltip.into();
    }
}

/// Pure-Rust representation of a `QLineEdit` (`ui.podcastURL`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QLineEdit {
    pub text: String,
}

impl QLineEdit {
    /// Creates an empty `QLineEdit`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current text (`QLineEdit::text`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Sets the line edit text (`QLineEdit::setText`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Clears the line edit text (`QLineEdit::clear`).
    pub fn clear(&mut self) {
        self.text.clear();
    }
}

/// Pure-Rust representation of a `QListWidget` (`ui.podcastList`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QListWidget {
    items: Vec<String>,
    current_row: Option<usize>,
    pub drag_enabled: bool,
    pub drag_drop_mode: DragDropMode,
    pub alternating_row_colors: bool,
}

impl Default for QListWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl QListWidget {
    /// Creates a `QListWidget` with the defaults configured in `podcast_configuration.ui`.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_row: None,
            drag_enabled: true,
            drag_drop_mode: DragDropMode::InternalMove,
            alternating_row_colors: true,
        }
    }

    /// Appends a URL entry to the list (`QListWidget::addItem`).
    pub fn add_item(&mut self, item: impl Into<String>) {
        self.items.push(item.into());
    }

    /// Returns the number of items (`QListWidget::count`).
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the item text at `row`, if within bounds (`QListWidget::item(i)->text()`).
    pub fn item(&self, row: usize) -> Option<&str> {
        self.items.get(row).map(String::as_str)
    }

    /// Returns all items as a slice.
    pub fn items(&self) -> &[String] {
        &self.items
    }

    /// Sets the currently selected row (`QListWidget::setCurrentRow`).
    pub fn set_current_row(&mut self, row: usize) -> VlcResult<()> {
        if row >= self.items.len() {
            return Err(VlcError::NotFound(format!(
                "podcast list row {row} out of range (len={})",
                self.items.len()
            )));
        }
        self.current_row = Some(row);
        Ok(())
    }

    /// Returns the currently selected row index, if any.
    pub const fn current_row(&self) -> Option<usize> {
        self.current_row
    }

    /// Returns the text of `currentItem()`, if any.
    pub fn current_item(&self) -> Option<&str> {
        self.current_row.and_then(|row| self.item(row))
    }

    /// Deletes `currentItem()`, returning the removed string if one was selected.
    pub fn remove_current_item(&mut self) -> Option<String> {
        let row = self.current_row?;
        if row >= self.items.len() {
            self.current_row = None;
            return None;
        }
        let removed = self.items.remove(row);
        self.current_row = if self.items.is_empty() {
            None
        } else {
            Some(row.min(self.items.len() - 1))
        };
        Some(removed)
    }
}

/// Button entry registered inside [`QDialogButtonBox`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButtonEntry {
    pub button: QPushButton,
    pub role: DialogButtonRole,
}

/// Pure-Rust representation of `QDialogButtonBox` (`ui.okCancel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QDialogButtonBox {
    buttons: Vec<DialogButtonEntry>,
}

impl QDialogButtonBox {
    /// Creates an empty button box (`QDialogButtonBox::NoButton`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a button with an explicit role (`QDialogButtonBox::addButton`).
    pub fn add_button(&mut self, button: QPushButton, role: DialogButtonRole) {
        self.buttons.push(DialogButtonEntry { button, role });
    }

    /// Returns the registered buttons.
    pub fn buttons(&self) -> &[DialogButtonEntry] {
        &self.buttons
    }
}

/// Auto-generated UI bindings mirroring `Ui::PodcastConfiguration` (`ui_podcast_configuration.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UiPodcastConfiguration {
    pub podcast_list: QListWidget,
    pub podcast_url: QLineEdit,
    pub podcast_add: QPushButton,
    pub podcast_delete: QPushButton,
    pub ok_cancel: QDialogButtonBox,
    pub is_setup: bool,
}

impl Default for UiPodcastConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

impl UiPodcastConfiguration {
    /// Constructs uninitialized UI widgets for `Ui::PodcastConfiguration`.
    pub fn new() -> Self {
        Self {
            podcast_list: QListWidget::new(),
            podcast_url: QLineEdit::new(),
            podcast_add: QPushButton::new("Add"),
            podcast_delete: QPushButton::new("Delete"),
            ok_cancel: QDialogButtonBox::new(),
            is_setup: false,
        }
    }

    /// Initializes the UI bindings (`ui.setupUi(this)`).
    pub fn setup_ui(&mut self) {
        self.podcast_list.drag_enabled = true;
        self.podcast_list.drag_drop_mode = DragDropMode::InternalMove;
        self.podcast_list.alternating_row_colors = true;
        self.podcast_add.text = "Add".to_string();
        self.podcast_delete.text = "Delete".to_string();
        self.is_setup = true;
    }
}

/// Pure-Rust representation of `class PodcastConfigDialog : public QVLCDialog`
/// declared in `modules/gui/qt/dialogs/podcast/podcast_configuration.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct PodcastConfigDialog {
    dialog: QVlcDialog,
    intf: QtIntf,
    ui: UiPodcastConfiguration,
}

impl PodcastConfigDialog {
    /// Constructs `PodcastConfigDialog(qt_intf_t *)`, initializing UI widgets and
    /// loading `podcast-urls` delimited by `'|'`.
    pub fn new(intf: QtIntf) -> Self {
        let dialog = QVlcDialog::new(&intf);
        let mut ui = UiPodcastConfiguration::new();
        ui.setup_ui();
        ui.podcast_delete.set_tool_tip("Deletes the selected item");
        ui.ok_cancel
            .add_button(QPushButton::new("&Close"), DialogButtonRole::AcceptRole);
        ui.ok_cancel
            .add_button(QPushButton::new("&Cancel"), DialogButtonRole::RejectRole);

        if let Some(raw_urls) = intf.podcast_urls.as_deref() {
            for url in raw_urls.split(PODCAST_URLS_SEPARATOR) {
                ui.podcast_list.add_item(url);
            }
        }

        Self { dialog, intf, ui }
    }

    /// Slot `PodcastConfigDialog::accept()`: joins configured podcast URLs with `'|'`
    /// and writes them back to `"podcast-urls"`.
    pub fn accept(&mut self) {
        let joined = self.ui.podcast_list.items().join("|");
        self.intf.podcast_urls = Some(joined);
        self.dialog.accepted = true;
        self.dialog.rejected = false;
        self.dialog.close();
    }

    /// Slot `QDialog::reject()`: marks the dialog as rejected and closes it without saving.
    pub fn reject(&mut self) {
        self.dialog.rejected = true;
        self.dialog.accepted = false;
        self.dialog.close();
    }

    /// Slot `PodcastConfigDialog::add()`: appends `ui.podcastURL` when non-empty and clears it.
    pub fn add(&mut self) {
        if !self.ui.podcast_url.text().is_empty() {
            let url = self.ui.podcast_url.text().to_string();
            self.ui.podcast_list.add_item(url);
            self.ui.podcast_url.clear();
        }
    }

    /// Validated helper that appends `ui.podcastURL` or returns an error when empty.
    pub fn add_checked(&mut self) -> VlcResult<usize> {
        if self.ui.podcast_url.text().is_empty() {
            return Err(VlcError::InvalidArg(
                "podcast URL input is empty".to_string(),
            ));
        }
        self.add();
        Ok(self.ui.podcast_list.count() - 1)
    }

    /// Slot `PodcastConfigDialog::remove()`: removes the currently selected item from `ui.podcastList`.
    pub fn remove(&mut self) -> Option<String> {
        self.ui.podcast_list.remove_current_item()
    }

    /// Returns a reference to the underlying [`QVlcDialog`].
    pub const fn dialog(&self) -> &QVlcDialog {
        &self.dialog
    }

    /// Returns a mutable reference to the underlying [`QVlcDialog`].
    pub fn dialog_mut(&mut self) -> &mut QVlcDialog {
        &mut self.dialog
    }

    /// Returns a reference to the attached [`QtIntf`].
    pub const fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Returns a reference to `Ui::PodcastConfiguration`.
    pub const fn ui(&self) -> &UiPodcastConfiguration {
        &self.ui
    }

    /// Returns a mutable reference to `Ui::PodcastConfiguration`.
    pub fn ui_mut(&mut self) -> &mut UiPodcastConfiguration {
        &mut self.ui
    }
}

impl Drop for PodcastConfigDialog {
    fn drop(&mut self) {
        self.dialog.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_ui_and_parses_pipe_separated_urls() {
        let intf = QtIntf {
            opacity: 0.95,
            podcast_urls: Some("https://example.com/a.rss|https://example.com/b.rss".to_string()),
        };
        let dialog = PodcastConfigDialog::new(intf);
        assert_eq!(QVLC_PODCAST_CONFIGURATION_DIALOG_H_, 1);
        assert!(dialog.ui().is_setup);
        assert_eq!(dialog.ui().podcast_list.count(), 2);
        assert_eq!(
            dialog.ui().podcast_list.item(0),
            Some("https://example.com/a.rss")
        );
        assert_eq!(
            dialog.ui().podcast_list.item(1),
            Some("https://example.com/b.rss")
        );
        assert_eq!(dialog.ui().podcast_delete.tooltip, "Deletes the selected item");
        assert_eq!(dialog.ui().ok_cancel.buttons().len(), 2);
    }

    #[test]
    fn add_appends_non_empty_url_and_clears_line_edit() {
        let mut dialog = PodcastConfigDialog::new(QtIntf::default());
        dialog.add();
        assert_eq!(dialog.ui().podcast_list.count(), 0);
        assert!(dialog.add_checked().is_err());

        dialog
            .ui_mut()
            .podcast_url
            .set_text("https://feeds.example.org/podcast.xml");
        dialog.add();
        assert_eq!(dialog.ui().podcast_list.count(), 1);
        assert_eq!(
            dialog.ui().podcast_list.item(0),
            Some("https://feeds.example.org/podcast.xml")
        );
        assert_eq!(dialog.ui().podcast_url.text(), "");
    }

    #[test]
    fn remove_deletes_selected_item_and_updates_selection() {
        let intf = QtIntf {
            podcast_urls: Some("https://a.test/1|https://a.test/2".to_string()),
            ..QtIntf::default()
        };
        let mut dialog = PodcastConfigDialog::new(intf);

        assert_eq!(dialog.remove(), None);
        dialog
            .ui_mut()
            .podcast_list
            .set_current_row(0)
            .expect("select first podcast");
        let removed = dialog.remove();
        assert_eq!(removed.as_deref(), Some("https://a.test/1"));
        assert_eq!(dialog.ui().podcast_list.count(), 1);
        assert_eq!(dialog.ui().podcast_list.current_item(), Some("https://a.test/2"));
        assert!(dialog.ui_mut().podcast_list.set_current_row(5).is_err());
    }

    #[test]
    fn accept_serializes_urls_and_reject_preserves_existing_config() {
        let intf = QtIntf {
            podcast_urls: Some("https://orig.test/rss".to_string()),
            ..QtIntf::default()
        };
        let mut dialog = PodcastConfigDialog::new(intf);
        dialog.dialog_mut().show();
        assert!(dialog.dialog().visible);

        dialog
            .ui_mut()
            .podcast_url
            .set_text("https://added.test/rss");
        dialog.add();
        dialog.accept();

        assert!(!dialog.dialog().visible);
        assert!(dialog.dialog().accepted);
        assert_eq!(
            dialog.intf().podcast_urls.as_deref(),
            Some("https://orig.test/rss|https://added.test/rss")
        );

        dialog
            .ui_mut()
            .podcast_url
            .set_text("https://unsaved.test/rss");
        dialog.add();
        dialog.reject();
        assert!(dialog.dialog().rejected);
        assert_eq!(
            dialog.intf().podcast_urls.as_deref(),
            Some("https://orig.test/rss|https://added.test/rss")
        );
    }
}
