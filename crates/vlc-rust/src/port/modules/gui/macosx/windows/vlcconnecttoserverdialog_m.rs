//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCConnectToServerDialog.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne <fkuehne -at- videolan.org>
//!
//! Ported under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version (GPL-2.0-or-later / LGPL-2.1-or-later
//! compatibility preserved per upstream provenance).

use std::collections::BTreeSet;

use crate::prelude::*;

/// User-defaults key storing recent server MRLs (`VLCConnectToServerRecentsDefaultsKey`).
pub const VLC_CONNECT_TO_SERVER_RECENTS_DEFAULTS_KEY: &str = "VLCConnectToServerRecents";

/// Maximum number of remembered server MRLs (`VLCConnectToServerMaxRecents`).
pub const VLC_CONNECT_TO_SERVER_MAX_RECENTS: usize = 8;

/// Default address field placeholder (`smb://user@server.example.com/`).
pub const DEFAULT_SERVER_PLACEHOLDER: &str = "smb://user@server.example.com/";

/// Dialog message title (`_NS("Connect to Server")`).
pub const DIALOG_TITLE: &str = "Connect to Server";

/// Dialog informative prompt (`_NS("Enter a server address to browse.")`).
pub const DIALOG_INFORMATIVE_TEXT: &str = "Enter a server address to browse.";

/// Primary action button label (`_NS("Connect")`).
pub const CONNECT_BUTTON_TITLE: &str = "Connect";

/// Secondary action button label (`_NS("Cancel")`).
pub const CANCEL_BUTTON_TITLE: &str = "Cancel";

/// Accessory view width in points (`NSMakeRect(0, 0, 420, 56)`).
pub const ACCESSORY_VIEW_WIDTH: f64 = 420.0;

/// Accessory view height in points (`NSMakeRect(0, 0, 420, 56)`).
pub const ACCESSORY_VIEW_HEIGHT: f64 = 56.0;

/// Vertical spacing between the address combo box and protocol hint label (`constant:6`).
pub const HINT_TOP_SPACING: f64 = 6.0;

/// Module-to-URI-scheme mapping used by `supportedSchemesHint`.
const MODULE_SCHEME_MAP: &[(&str, &[&str])] = &[
    ("webdav", &["webdav", "webdavs"]),
    ("smb2", &["smb"]),
    ("ftp", &["ftp", "ftps", "ftpes"]),
    ("sftp", &["sftp"]),
    ("nfs", &["nfs"]),
];

/// Modal button outcome corresponding to `NSAlertFirstButtonReturn` vs cancel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DialogAction {
    /// User clicked the primary "Connect" button (`NSAlertFirstButtonReturn`).
    Connect,
    /// User clicked "Cancel" or dismissed the modal dialog.
    Cancel,
}

/// Abstracts `vlc_modules.h` (`module_exists`) checks for supported network access modules.
pub trait ModuleProbe {
    /// Returns `true` if the named VLC module is available.
    fn module_exists(&self, module_name: &str) -> bool;
}

/// In-memory set of available VLC module names implementing [`ModuleProbe`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvailableModules {
    modules: BTreeSet<String>,
}

impl AvailableModules {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry populated with all network server modules recognized by the dialog.
    pub fn with_all_server_modules() -> Self {
        let mut set = BTreeSet::new();
        for &(module_name, _) in MODULE_SCHEME_MAP {
            set.insert(module_name.to_string());
        }
        Self { modules: set }
    }

    /// Creates a registry from an iterator of module names.
    pub fn from_names<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            modules: names.into_iter().map(Into::into).collect(),
        }
    }

    /// Registers a module name as available.
    pub fn insert(&mut self, module_name: impl Into<String>) {
        self.modules.insert(module_name.into());
    }
}

impl ModuleProbe for AvailableModules {
    fn module_exists(&self, module_name: &str) -> bool {
        self.modules.contains(module_name)
    }
}

/// Abstracts `NSUserDefaults` string-array persistence for recent server MRLs.
pub trait RecentsStore {
    /// Loads the stored string array for `key`, if present.
    fn string_array_for_key(&self, key: &str) -> Option<Vec<String>>;

    /// Persists the string array `values` under `key`.
    fn set_string_array_for_key(&mut self, key: &str, values: &[String]);
}

/// In-memory [`RecentsStore`] suitable for headless callers and tests.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InMemoryRecentsStore {
    entries: std::collections::HashMap<String, Vec<String>>,
}

impl InMemoryRecentsStore {
    /// Creates an empty in-memory defaults store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl RecentsStore for InMemoryRecentsStore {
    fn string_array_for_key(&self, key: &str) -> Option<Vec<String>> {
        self.entries.get(key).cloned()
    }

    fn set_string_array_for_key(&mut self, key: &str, values: &[String]) {
        self.entries.insert(key.to_string(), values.to_vec());
    }
}

/// Layout and copy specification produced by `buildAccessoryView` and `show`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectToServerDialogViewSpec {
    pub title: &'static str,
    pub informative_text: &'static str,
    pub connect_button_title: &'static str,
    pub cancel_button_title: &'static str,
    pub placeholder: &'static str,
    pub supported_schemes_hint: String,
    pub content_width: f64,
    pub content_height: f64,
    pub hint_top_spacing: f64,
    pub connect_enabled: bool,
}

/// Returns the list of supported URL schemes in upstream order for a [`ModuleProbe`].
pub fn supported_schemes(probe: &dyn ModuleProbe) -> Vec<&'static str> {
    let mut schemes = Vec::new();
    for &(module_name, module_schemes) in MODULE_SCHEME_MAP {
        if probe.module_exists(module_name) {
            schemes.extend_from_slice(module_schemes);
        }
    }
    schemes
}

/// Builds the localized hint string `"Supported protocols: ..."` (`supportedSchemesHint`).
pub fn format_supported_schemes_hint(probe: &dyn ModuleProbe) -> String {
    let schemes = supported_schemes(probe);
    format!("Supported protocols: {}", schemes.join(", "))
}

/// Validates and trims a server MRL string using the same rules as `currentMrl`:
/// - trims leading/trailing whitespace and newlines,
/// - rejects empty strings or strings containing unescaped ASCII whitespace/control bytes,
/// - requires a non-empty RFC 3986 scheme and a non-empty authority host.
pub fn validate_server_mrl(raw: &str) -> VlcResult<String> {
    let input = raw.trim();
    if input.is_empty() {
        return Err(VlcError::InvalidArg("server address is empty".to_string()));
    }

    if input
        .bytes()
        .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(VlcError::InvalidArg(
            "server address contains invalid whitespace or control characters".to_string(),
        ));
    }

    let Some(colon_idx) = input.find(':') else {
        return Err(VlcError::InvalidArg(
            "server address is missing a URL scheme".to_string(),
        ));
    };

    let scheme = &input[..colon_idx];
    if !is_valid_scheme(scheme) {
        return Err(VlcError::InvalidArg(format!(
            "invalid URL scheme: {scheme:?}"
        )));
    }

    let after_colon = &input[colon_idx + 1..];
    let Some(after_slashes) = after_colon.strip_prefix("//") else {
        return Err(VlcError::InvalidArg(
            "server address is missing authority '//'".to_string(),
        ));
    };

    let authority_end = after_slashes
        .find(['/', '?', '#'])
        .unwrap_or(after_slashes.len());
    let authority = &after_slashes[..authority_end];
    if authority.is_empty() {
        return Err(VlcError::InvalidArg(
            "server address is missing a host".to_string(),
        ));
    }

    // Strip optional `userinfo@` prefix; reject an empty host after `@`.
    let host_port = match authority.rfind('@') {
        Some(at_idx) => &authority[at_idx + 1..],
        None => authority,
    };

    if !has_non_empty_host(host_port) {
        return Err(VlcError::InvalidArg(
            "server address has an empty host".to_string(),
        ));
    }

    Ok(input.to_string())
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn has_non_empty_host(host_port: &str) -> bool {
    if host_port.is_empty() {
        return false;
    }
    if let Some(rest) = host_port.strip_prefix('[') {
        let Some(close_idx) = rest.find(']') else {
            return false;
        };
        let ipv6_inner = &rest[..close_idx];
        if ipv6_inner.is_empty() {
            return false;
        }
        let trailing = &rest[close_idx + 1..];
        return trailing.is_empty() || is_valid_optional_port(trailing);
    }
    let host = match host_port.find(':') {
        Some(colon_idx) => {
            if !is_valid_optional_port(&host_port[colon_idx..]) {
                return false;
            }
            &host_port[..colon_idx]
        }
        None => host_port,
    };
    !host.is_empty()
}

fn is_valid_optional_port(port_part: &str) -> bool {
    let Some(digits) = port_part.strip_prefix(':') else {
        return false;
    };
    digits.bytes().all(|b| b.is_ascii_digit())
}

/// Pure-Rust state controller mirroring `VLCConnectToServerDialog`.
#[derive(Debug, Clone)]
pub struct VLCConnectToServerDialog {
    address_text: String,
    connect_enabled: bool,
    selected_recent_index: Option<usize>,
    recents: Vec<String>,
    modules: AvailableModules,
}

impl Default for VLCConnectToServerDialog {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCConnectToServerDialog {
    /// Creates a new dialog controller with an empty recent list and all known modules enabled.
    pub fn new() -> Self {
        Self {
            address_text: String::new(),
            connect_enabled: false,
            selected_recent_index: None,
            recents: Vec::new(),
            modules: AvailableModules::with_all_server_modules(),
        }
    }

    /// Initializes the dialog controller by reading saved recents from `store`
    /// (mirroring `- (instancetype)init`).
    pub fn with_store(store: &dyn RecentsStore, modules: AvailableModules) -> Self {
        let recents = store
            .string_array_for_key(VLC_CONNECT_TO_SERVER_RECENTS_DEFAULTS_KEY)
            .unwrap_or_default();
        Self {
            address_text: String::new(),
            connect_enabled: false,
            selected_recent_index: None,
            recents,
            modules,
        }
    }

    /// Sets the available VLC modules used for [`Self::supported_schemes_hint`].
    pub fn set_modules(&mut self, modules: AvailableModules) {
        self.modules = modules;
    }

    /// Returns the current raw address field value.
    pub fn address_text(&self) -> &str {
        &self.address_text
    }

    /// Returns whether the Connect button should be enabled (`_connectButton.enabled`).
    pub fn is_connect_enabled(&self) -> bool {
        self.connect_enabled
    }

    /// Returns the ordered list of recent server MRLs (most recent first).
    pub fn recents(&self) -> &[String] {
        &self.recents
    }

    /// Returns the currently selected combo box index, if any.
    pub fn selected_recent_index(&self) -> Option<usize> {
        self.selected_recent_index
    }

    /// Computes the supported protocols hint string using the configured module probe.
    pub fn supported_schemes_hint(&self) -> String {
        format_supported_schemes_hint(&self.modules)
    }

    /// Computes the supported protocols hint string using an explicit [`ModuleProbe`].
    pub fn supported_schemes_hint_with(&self, probe: &dyn ModuleProbe) -> String {
        format_supported_schemes_hint(probe)
    }

    /// Builds the view/accessory specification matching `buildAccessoryView` and `show`.
    pub fn build_view_spec(&self) -> ConnectToServerDialogViewSpec {
        ConnectToServerDialogViewSpec {
            title: DIALOG_TITLE,
            informative_text: DIALOG_INFORMATIVE_TEXT,
            connect_button_title: CONNECT_BUTTON_TITLE,
            cancel_button_title: CANCEL_BUTTON_TITLE,
            placeholder: DEFAULT_SERVER_PLACEHOLDER,
            supported_schemes_hint: self.supported_schemes_hint(),
            content_width: ACCESSORY_VIEW_WIDTH,
            content_height: ACCESSORY_VIEW_HEIGHT,
            hint_top_spacing: HINT_TOP_SPACING,
            connect_enabled: self.connect_enabled,
        }
    }

    /// Returns the number of recent items (`numberOfItemsInComboBox:`).
    pub fn number_of_items_in_combo_box(&self) -> usize {
        self.recents.len()
    }

    /// Returns the recent item at `index` (`comboBox:objectValueForItemAtIndex:`).
    pub fn object_value_for_item_at_index(&self, index: usize) -> Option<&str> {
        self.recents.get(index).map(String::as_str)
    }

    /// Returns the first recent MRL matching `prefix` case-insensitively (`comboBox:completedString:`).
    pub fn completed_string(&self, prefix: &str) -> Option<&str> {
        let needle = prefix.to_lowercase();
        self.recents
            .iter()
            .find(|entry| entry.to_lowercase().starts_with(&needle))
            .map(String::as_str)
    }

    /// Handles text editing changes (`controlTextDidChange:`).
    pub fn control_text_did_change(&mut self, text: impl Into<String>) {
        self.address_text = text.into();
        self.selected_recent_index = None;
        self.update_connect_enabled();
    }

    /// Handles combo box item selection (`comboBoxSelectionDidChange:`).
    pub fn combo_box_selection_did_change(&mut self, index: Option<usize>) {
        self.selected_recent_index = index;
        if let Some(entry) = index.and_then(|idx| self.recents.get(idx)) {
            self.address_text = entry.clone();
        }
        self.update_connect_enabled();
    }

    /// Recomputes `connect_enabled` from [`Self::current_mrl`] (`updateConnectEnabled`).
    pub fn update_connect_enabled(&mut self) {
        self.connect_enabled = self.current_mrl().is_some();
    }

    /// Validates and returns the trimmed MRL if it has a non-empty scheme and host (`currentMrl`).
    pub fn current_mrl(&self) -> Option<String> {
        validate_server_mrl(&self.address_text).ok()
    }

    /// Prepends `mrl` to recents, deduplicates, caps at [`VLC_CONNECT_TO_SERVER_MAX_RECENTS`],
    /// and optionally persists to `store` (`rememberRecent:`).
    pub fn remember_recent(&mut self, mrl: &str, store: Option<&mut dyn RecentsStore>) {
        self.recents.retain(|entry| entry != mrl);
        self.recents.insert(0, mrl.to_string());
        while self.recents.len() > VLC_CONNECT_TO_SERVER_MAX_RECENTS {
            self.recents.pop();
        }
        if let Some(defaults) = store {
            defaults.set_string_array_for_key(
                VLC_CONNECT_TO_SERVER_RECENTS_DEFAULTS_KEY,
                &self.recents,
            );
        }
    }

    /// Executes the modal dialog lifecycle (`show`):
    /// 1. Builds the initial view specification (with Connect disabled until valid input).
    /// 2. Invokes `present` to obtain the user's [`DialogAction`] (and allow editing `self`).
    /// 3. If `DialogAction::Connect` and [`Self::current_mrl`] is valid, records the MRL in
    ///    recents/store and dispatches `browse_folder(&mrl)`.
    pub fn show_with<P, F>(
        &mut self,
        store: Option<&mut dyn RecentsStore>,
        present: P,
        browse_folder: F,
    ) -> Option<String>
    where
        P: FnOnce(&mut Self, ConnectToServerDialogViewSpec) -> DialogAction,
        F: FnOnce(&str),
    {
        self.connect_enabled = self.current_mrl().is_some();
        let spec = self.build_view_spec();
        if present(self, spec) != DialogAction::Connect {
            return None;
        }

        let mrl = self.current_mrl()?;
        self.remember_recent(&mrl, store);
        browse_folder(&mrl);
        Some(mrl)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_schemes_hint_respects_available_modules_and_order() {
        let mut modules = AvailableModules::new();
        modules.insert("ftp");
        modules.insert("webdav");
        modules.insert("nfs");

        let dialog = VLCConnectToServerDialog::with_store(&InMemoryRecentsStore::new(), modules);
        assert_eq!(
            dialog.supported_schemes_hint(),
            "Supported protocols: webdav, webdavs, ftp, ftps, ftpes, nfs"
        );

        let all = AvailableModules::with_all_server_modules();
        assert_eq!(
            format_supported_schemes_hint(&all),
            "Supported protocols: webdav, webdavs, smb, ftp, ftps, ftpes, sftp, nfs"
        );
    }

    #[test]
    fn current_mrl_validation_and_button_enablement() {
        let mut dialog = VLCConnectToServerDialog::new();
        assert!(!dialog.is_connect_enabled());
        assert_eq!(dialog.current_mrl(), None);

        // Missing host or scheme or containing whitespace should stay invalid.
        for bad in [
            "",
            "   \n\t ",
            "server.example.com",
            "smb://",
            "smb:///share",
            "smb://user@",
            "smb://:445/share",
            "smb://[]/share",
            "smb://host name/share",
            "file:///Users/test",
        ] {
            dialog.control_text_did_change(bad);
            assert_eq!(dialog.current_mrl(), None, "expected {bad:?} to be rejected");
            assert!(!dialog.is_connect_enabled());
        }

        // Valid MRL with surrounding whitespace trims and enables Connect.
        dialog.control_text_did_change("  smb://user@server.example.com/media  \n");
        assert_eq!(
            dialog.current_mrl().as_deref(),
            Some("smb://user@server.example.com/media")
        );
        assert!(dialog.is_connect_enabled());

        // IPv6 host with port is valid.
        dialog.control_text_did_change("sftp://alice@[2001:db8::1]:2222/videos");
        assert_eq!(
            dialog.current_mrl().as_deref(),
            Some("sftp://alice@[2001:db8::1]:2222/videos")
        );
        assert!(dialog.is_connect_enabled());
    }

    #[test]
    fn remember_recent_deduplicates_moves_to_front_and_caps_at_max() {
        let mut store = InMemoryRecentsStore::new();
        let mut dialog = VLCConnectToServerDialog::new();

        for i in 1..=10 {
            let mrl = format!("smb://server{i}.local/share");
            dialog.remember_recent(&mrl, Some(&mut store));
        }

        assert_eq!(dialog.recents().len(), VLC_CONNECT_TO_SERVER_MAX_RECENTS);
        assert_eq!(dialog.recents()[0], "smb://server10.local/share");
        assert_eq!(dialog.recents()[7], "smb://server3.local/share");

        // Re-adding an existing item moves it to index 0 without growing length.
        dialog.remember_recent("smb://server5.local/share", Some(&mut store));
        assert_eq!(dialog.recents().len(), VLC_CONNECT_TO_SERVER_MAX_RECENTS);
        assert_eq!(dialog.recents()[0], "smb://server5.local/share");
        assert_eq!(
            store.string_array_for_key(VLC_CONNECT_TO_SERVER_RECENTS_DEFAULTS_KEY),
            Some(dialog.recents().to_vec())
        );

        // Reloading from store restores the exact recent list.
        let reloaded = VLCConnectToServerDialog::with_store(
            &store,
            AvailableModules::with_all_server_modules(),
        );
        assert_eq!(reloaded.recents(), dialog.recents());
    }

    #[test]
    fn combo_box_data_source_completion_and_show_lifecycle() {
        let mut store = InMemoryRecentsStore::new();
        store.set_string_array_for_key(
            VLC_CONNECT_TO_SERVER_RECENTS_DEFAULTS_KEY,
            &[
                "SMB://NAS.local/Movies".to_string(),
                "sftp://build@host.example/".to_string(),
            ],
        );

        let mut dialog = VLCConnectToServerDialog::with_store(
            &store,
            AvailableModules::with_all_server_modules(),
        );
        assert_eq!(dialog.number_of_items_in_combo_box(), 2);
        assert_eq!(
            dialog.object_value_for_item_at_index(1),
            Some("sftp://build@host.example/")
        );
        assert_eq!(
            dialog.completed_string("smb://nas"),
            Some("SMB://NAS.local/Movies")
        );
        assert_eq!(dialog.completed_string("ftp://"), None);

        // Cancel flow does not browse or mutate recents.
        let mut browsed: Vec<String> = Vec::new();
        let canceled = dialog.show_with(
            Some(&mut store),
            |dlg, spec| {
                assert!(!spec.connect_enabled);
                dlg.combo_box_selection_did_change(Some(1));
                assert!(dlg.is_connect_enabled());
                DialogAction::Cancel
            },
            |mrl| browsed.push(mrl.to_string()),
        );
        assert_eq!(canceled, None);
        assert!(browsed.is_empty());

        // Connect flow validates, updates recents, and invokes browse_folder.
        let connected = dialog.show_with(
            Some(&mut store),
            |dlg, _| {
                dlg.combo_box_selection_did_change(Some(1));
                DialogAction::Connect
            },
            |mrl| browsed.push(mrl.to_string()),
        );
        assert_eq!(connected.as_deref(), Some("sftp://build@host.example/"));
        assert_eq!(browsed, vec!["sftp://build@host.example/".to_string()]);
        assert_eq!(dialog.recents()[0], "sftp://build@host.example/");
    }
}
