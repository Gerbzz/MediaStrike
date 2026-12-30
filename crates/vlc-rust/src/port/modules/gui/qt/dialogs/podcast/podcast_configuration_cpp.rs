//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/dialogs/podcast/podcast_configuration.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/dialogs/podcast/podcast_configuration.cpp`
//! - Copyright (C) 2007 the VideoLAN team
//! - Authors: Antoine Cellerier <dionoea at videolan dot org>
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::collections::HashMap;

use crate::prelude::*;

/// VLC configuration key storing pipe-delimited podcast feed URLs.
pub const PODCAST_URLS_CONFIG_KEY: &str = "podcast-urls";

/// Services discovery module name referenced by the podcast dialog.
pub const PODCAST_MODULE_NAME: &str = "podcast";

/// Delimiter separating URLs in the `"podcast-urls"` configuration string.
pub const PODCAST_URL_SEPARATOR: char = '|';

/// Tooltip applied to the podcast delete button (`ui.podcastDelete`).
pub const DELETE_TOOLTIP: &str = "Deletes the selected item";

/// Label for the accept/close button (`QDialogButtonBox::AcceptRole`).
pub const CLOSE_BUTTON_LABEL: &str = "&Close";

/// Label for the reject/cancel button (`QDialogButtonBox::RejectRole`).
pub const CANCEL_BUTTON_LABEL: &str = "&Cancel";

/// Debug notice from upstream `PodcastConfigDialog::accept()` regarding module reload.
pub const RELOAD_DEBUG_MSG: &str =
    "You will need to reload the podcast module to take into account deleted podcast urls";

/// Role of a button in a dialog button box (`QDialogButtonBox::ButtonRole`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogButtonRole {
    AcceptRole,
    RejectRole,
}

/// Representation of a push button added to `ui.okCancel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DialogButton {
    pub label: String,
    pub role: DialogButtonRole,
}

/// Signal/slot action wired in `PodcastConfigDialog` constructor.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PodcastSignalConnection {
    AddClicked,
    DeleteClicked,
    OkClickedClose,
}

/// Headless UI model corresponding to `Ui::PodcastConfiguration`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PodcastConfigUi {
    pub podcast_url: String,
    pub podcast_list: Vec<String>,
    pub current_row: Option<usize>,
    pub delete_tooltip: String,
    pub buttons: Vec<DialogButton>,
    pub connections: Vec<PodcastSignalConnection>,
    pub closed: bool,
}

impl Default for PodcastConfigUi {
    fn default() -> Self {
        Self {
            podcast_url: String::new(),
            podcast_list: Vec::new(),
            current_row: None,
            delete_tooltip: DELETE_TOOLTIP.to_string(),
            buttons: vec![
                DialogButton {
                    label: CLOSE_BUTTON_LABEL.to_string(),
                    role: DialogButtonRole::AcceptRole,
                },
                DialogButton {
                    label: CANCEL_BUTTON_LABEL.to_string(),
                    role: DialogButtonRole::RejectRole,
                },
            ],
            connections: vec![
                PodcastSignalConnection::AddClicked,
                PodcastSignalConnection::DeleteClicked,
                PodcastSignalConnection::OkClickedClose,
            ],
            closed: false,
        }
    }
}

/// Abstraction over VLC's `config_GetPsz` / `config_PutPsz` for `"podcast-urls"`.
pub trait PodcastConfigBackend {
    /// Reads a string config option (`config_GetPsz`).
    fn get_psz(&self, name: &str) -> Option<String>;

    /// Writes a string config option (`config_PutPsz`).
    fn put_psz(&mut self, name: &str, value: &str);
}

/// In-memory configuration store backed by `VlcValue::String` entries.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InMemoryPodcastConfig {
    values: HashMap<String, VlcValue>,
}

impl InMemoryPodcastConfig {
    /// Creates an empty configuration store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a store pre-populated with `"podcast-urls"`.
    pub fn with_podcast_urls(urls: impl Into<String>) -> Self {
        let mut store = Self::new();
        store.put_psz(PODCAST_URLS_CONFIG_KEY, &urls.into());
        store
    }

    /// Returns the raw `VlcValue` entry for a key, if present.
    pub fn get_value(&self, name: &str) -> Option<&VlcValue> {
        self.values.get(name)
    }
}

impl PodcastConfigBackend for InMemoryPodcastConfig {
    fn get_psz(&self, name: &str) -> Option<String> {
        match self.values.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn put_psz(&mut self, name: &str, value: &str) {
        self.values
            .insert(name.to_string(), VlcValue::String(value.to_string()));
    }
}

/// Splits a raw `podcast-urls` config string on `'|'` matching VLC's `strchr` loop.
///
/// When `raw` is `None`, returns an empty list (no items added).
/// When `raw` is `Some(s)`, splits `s` on `PODCAST_URL_SEPARATOR` (`'|'`),
/// matching C's `while (1)` `strchr(psz_url, '|')` behavior including empty segments.
pub fn parse_podcast_urls(raw: Option<&str>) -> Vec<String> {
    match raw {
        None => Vec::new(),
        Some(s) => s.split(PODCAST_URL_SEPARATOR).map(str::to_string).collect(),
    }
}

/// Joins podcast URL items with `'|'` matching `PodcastConfigDialog::accept()`.
pub fn format_podcast_urls(urls: &[String]) -> String {
    urls.join("|")
}

/// Pure-Rust representation of `PodcastConfigDialog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PodcastConfigDialog {
    ui: PodcastConfigUi,
}

impl Default for PodcastConfigDialog {
    fn default() -> Self {
        Self::from_raw_urls(None)
    }
}

impl PodcastConfigDialog {
    /// Constructs a `PodcastConfigDialog`, reading `PODCAST_URLS_CONFIG_KEY` from `config`
    /// if provided.
    pub fn new(config: Option<&dyn PodcastConfigBackend>) -> Self {
        let raw = config.and_then(|cfg| cfg.get_psz(PODCAST_URLS_CONFIG_KEY));
        Self::from_raw_urls(raw.as_deref())
    }

    /// Constructs a `PodcastConfigDialog` directly from an optional raw `podcast-urls` string.
    pub fn from_raw_urls(raw_urls: Option<&str>) -> Self {
        let mut ui = PodcastConfigUi::default();
        ui.podcast_list = parse_podcast_urls(raw_urls);
        Self { ui }
    }

    /// Returns a read-only view of the underlying UI state.
    pub fn ui(&self) -> &PodcastConfigUi {
        &self.ui
    }

    /// Sets the text in the `podcastURL` input field.
    pub fn set_podcast_url(&mut self, url: impl Into<String>) {
        self.ui.podcast_url = url.into();
    }

    /// Returns the current text in the `podcastURL` input field.
    pub fn podcast_url(&self) -> &str {
        &self.ui.podcast_url
    }

    /// Returns all items currently in `podcastList`.
    pub fn items(&self) -> &[String] {
        &self.ui.podcast_list
    }

    /// Sets the active selection row in `podcastList`.
    pub fn set_current_row(&mut self, row: Option<usize>) -> VlcResult<()> {
        match row {
            None => {
                self.ui.current_row = None;
                Ok(())
            }
            Some(idx) if idx < self.ui.podcast_list.len() => {
                self.ui.current_row = Some(idx);
                Ok(())
            }
            Some(idx) => Err(VlcError::InvalidArg(format!(
                "podcast row index {idx} out of bounds (len={})",
                self.ui.podcast_list.len()
            ))),
        }
    }

    /// Returns the currently selected row index, if any.
    pub fn current_row(&self) -> Option<usize> {
        self.ui.current_row
    }

    /// Returns the currently selected item text, if any.
    pub fn current_item(&self) -> Option<&str> {
        self.ui
            .current_row
            .and_then(|idx| self.ui.podcast_list.get(idx))
            .map(String::as_str)
    }

    /// Returns whether `close()` has been invoked on the dialog.
    pub fn is_closed(&self) -> bool {
        self.ui.closed
    }

    /// Marks the dialog closed (`okButton` -> `close()`).
    pub fn close(&mut self) {
        self.ui.closed = true;
    }

    /// Serializes `podcastList` into the `'|'`-delimited `"podcast-urls"` format.
    pub fn serialized_urls(&self) -> String {
        format_podcast_urls(&self.ui.podcast_list)
    }

    /// Slot `PodcastConfigDialog::accept()`: joins all `podcastList` items with `'|'`
    /// and stores the result under `"podcast-urls"` via `config.put_psz`.
    ///
    /// Note: Upstream leaves `playlist_IsServicesDiscoveryLoaded(THEPL, "podcast")`
    /// commented out with a FIXME; this port likewise persists `"podcast-urls"`
    /// directly without mutating a services discovery playlist variable.
    pub fn accept(&self, config: &mut dyn PodcastConfigBackend) -> String {
        let urls = self.serialized_urls();
        config.put_psz(PODCAST_URLS_CONFIG_KEY, &urls);
        urls
    }

    /// Slot `PodcastConfigDialog::add()`: appends `podcastURL` to `podcastList` when
    /// non-empty, then clears `podcastURL`. Returns `true` if an item was added.
    pub fn add(&mut self) -> bool {
        if !self.ui.podcast_url.is_empty() {
            let item = std::mem::take(&mut self.ui.podcast_url);
            self.ui.podcast_list.push(item);
            true
        } else {
            false
        }
    }

    /// Slot `PodcastConfigDialog::remove()`: removes the currently selected item from
    /// `podcastList`, returning the removed URL if one was selected.
    pub fn remove(&mut self) -> Option<String> {
        let idx = self.ui.current_row?;
        if idx >= self.ui.podcast_list.len() {
            self.ui.current_row = None;
            return None;
        }
        let removed = self.ui.podcast_list.remove(idx);
        self.ui.current_row = if self.ui.podcast_list.is_empty() {
            None
        } else {
            Some(idx.min(self.ui.podcast_list.len() - 1))
        };
        Some(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_from_config_and_parses_pipe_delimited_urls() {
        let cfg = InMemoryPodcastConfig::with_podcast_urls(
            "https://example.com/feed1.xml|https://example.com/feed2.xml",
        );
        let dlg = PodcastConfigDialog::new(Some(&cfg));

        assert_eq!(
            dlg.items(),
            &[
                "https://example.com/feed1.xml".to_string(),
                "https://example.com/feed2.xml".to_string()
            ]
        );
        assert_eq!(dlg.ui().delete_tooltip, DELETE_TOOLTIP);
        assert_eq!(dlg.ui().buttons.len(), 2);
        assert_eq!(dlg.ui().buttons[0].label, CLOSE_BUTTON_LABEL);
        assert_eq!(dlg.ui().buttons[0].role, DialogButtonRole::AcceptRole);
        assert_eq!(dlg.ui().buttons[1].label, CANCEL_BUTTON_LABEL);
        assert_eq!(dlg.ui().buttons[1].role, DialogButtonRole::RejectRole);
    }

    #[test]
    fn none_config_yields_empty_list_while_empty_string_adds_one_empty_item() {
        let dlg_none = PodcastConfigDialog::new(None);
        assert!(dlg_none.items().is_empty());

        let cfg_empty = InMemoryPodcastConfig::with_podcast_urls("");
        let dlg_empty = PodcastConfigDialog::new(Some(&cfg_empty));
        assert_eq!(dlg_empty.items(), &[String::new()]);
    }

    #[test]
    fn add_ignores_empty_url_and_clears_after_non_empty_add() {
        let mut dlg = PodcastConfigDialog::default();

        assert!(!dlg.add());
        assert!(dlg.items().is_empty());

        dlg.set_podcast_url("https://feeds.example.org/show.rss");
        assert!(dlg.add());
        assert_eq!(dlg.podcast_url(), "");
        assert_eq!(
            dlg.items(),
            &["https://feeds.example.org/show.rss".to_string()]
        );
    }

    #[test]
    fn remove_and_accept_update_list_and_persist_config() {
        let mut cfg = InMemoryPodcastConfig::with_podcast_urls("a|b|c");
        let mut dlg = PodcastConfigDialog::new(Some(&cfg));

        assert_eq!(dlg.remove(), None);
        assert!(dlg.set_current_row(Some(3)).is_err());

        dlg.set_current_row(Some(1)).expect("valid row");
        assert_eq!(dlg.current_item(), Some("b"));
        assert_eq!(dlg.remove(), Some("b".to_string()));
        assert_eq!(dlg.items(), &["a".to_string(), "c".to_string()]);
        assert_eq!(dlg.current_item(), Some("c"));

        let saved = dlg.accept(&mut cfg);
        assert_eq!(saved, "a|c");
        assert_eq!(cfg.get_psz(PODCAST_URLS_CONFIG_KEY).as_deref(), Some("a|c"));

        dlg.close();
        assert!(dlg.is_closed());
    }
}
