//! Pure-Rust port of `modules/gui/qt/widgets/native/mlfolderseditor.hpp`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/widgets/native/mlfolderseditor.hpp`
//!   (Copyright (C) 2021 the VideoLAN team, Author: Prince Gupta,
//!    GPL-2.0-or-later)
//!
//! Provides `MlFoldersEditor`, a 3-column table-backed editor model for
//! managing media library folder entries (`Path`, `Remove`, `Reload`).
//! Pending additions (`new_entries`) and removals (`remove_entries`) are
//! staged locally until [`MlFoldersEditor::commit`] applies them to the
//! attached [`MlFoldersBaseModel`].

#![allow(dead_code)]

use crate::prelude::*;

/// Number of table columns in `MLFoldersEditor` (`Path`, `Remove`, `Reload`).
pub const ML_FOLDERS_EDITOR_COLUMN_COUNT: usize = 3;

/// Horizontal header labels configured by `MLFoldersEditor`.
pub const ML_FOLDERS_EDITOR_HEADER_LABELS: [&str; ML_FOLDERS_EDITOR_COLUMN_COUNT] =
    ["Path", "Remove", "Reload"];

/// Minimum horizontal header section size in pixels (`setMinimumSectionSize(100)`).
pub const ML_FOLDERS_EDITOR_MIN_SECTION_SIZE: u32 = 100;

/// Fixed horizontal header height in pixels (`setFixedHeight(24)`).
pub const ML_FOLDERS_EDITOR_HEADER_HEIGHT: u32 = 24;

/// Button glyph used for the "Remove" column.
pub const ML_FOLDERS_EDITOR_REMOVE_ICON: &str = "-";

/// Button glyph used for the "Reload" column (`⟳`).
pub const ML_FOLDERS_EDITOR_RELOAD_ICON: &str = "\u{27F3}";

/// Title passed to `QMessageBox::warning` on medialibrary operation failures.
pub const ML_FOLDERS_EDITOR_ERROR_TITLE: &str = "Medialibrary error";

/// Operations reported by `MLFoldersBaseModel::operationFailed`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum MlFolderOperation {
    Add = 0,
    Remove = 1,
    Ban = 2,
    Unban = 3,
}

impl MlFolderOperation {
    /// Converts a raw Qt signal `int operation` into [`MlFolderOperation`].
    pub const fn from_i32(op: i32) -> Option<Self> {
        match op {
            0 => Some(Self::Add),
            1 => Some(Self::Remove),
            2 => Some(Self::Ban),
            3 => Some(Self::Unban),
            _ => None,
        }
    }

    /// Formats the localized failure message used by `MLFoldersEditor::handleOpFailure`.
    pub fn format_failure_message(self, entry_point: &str) -> String {
        match self {
            Self::Add => format!("Failed to add \"{entry_point}\""),
            Self::Remove => format!("Failed to remove \"{entry_point}\""),
            Self::Ban => format!("Failed to ban \"{entry_point}\""),
            Self::Unban => format!("Failed to unban \"{entry_point}\""),
        }
    }
}

/// Pure-Rust representation of `QUrl` for media library folder MRLs.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlUrl {
    raw: String,
}

impl MlUrl {
    /// Creates a new [`MlUrl`] from a string or MRL.
    pub fn new(raw: impl Into<String>) -> Self {
        Self { raw: raw.into() }
    }

    /// Returns the raw URL / MRL string.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Returns `true` when this URL refers to a local file (`QUrl::isLocalFile`).
    pub fn is_local_file(&self) -> bool {
        let lower = self.raw.get(..7).map(str::to_ascii_lowercase);
        matches!(lower.as_deref(), Some("file://"))
    }

    /// Converts this URL to a human-readable display string (`urlToDisplayString`).
    pub fn to_display_string(&self) -> String {
        if self.is_local_file() {
            let rest = &self.raw[7..];
            if let Some(stripped) = rest.strip_prefix('/') {
                // Handle Windows drive paths encoded as `file:///C:/...`.
                let bytes = stripped.as_bytes();
                if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
                    return stripped.to_string();
                }
            }
            rest.to_string()
        } else {
            self.raw.clone()
        }
    }

    /// Returns a normalized string representation mirroring `QUrl::FormattingOptions`
    /// (`NormalizePathSegments` and optionally `StripTrailingSlash`).
    pub fn normalized(&self, strip_trailing_slash: bool, normalize_path_segments: bool) -> String {
        let (prefix, path_and_suffix) = split_scheme_and_authority(&self.raw);
        let (path, suffix) = split_query_and_fragment(path_and_suffix);

        let mut norm_path = if normalize_path_segments {
            normalize_segments(path)
        } else {
            path.to_string()
        };

        if strip_trailing_slash && norm_path.len() > 1 && norm_path.ends_with('/') {
            norm_path.pop();
        }

        let mut out = String::with_capacity(prefix.len() + norm_path.len() + suffix.len());
        out.push_str(&prefix);
        out.push_str(&norm_path);
        out.push_str(suffix);
        out
    }

    /// Compares two URLs using `QUrl::matches` semantics for path normalization
    /// and optional trailing-slash stripping.
    pub fn matches(
        &self,
        other: &Self,
        strip_trailing_slash: bool,
        normalize_path_segments: bool,
    ) -> bool {
        self.normalized(strip_trailing_slash, normalize_path_segments)
            == other.normalized(strip_trailing_slash, normalize_path_segments)
    }

    /// Matches two URLs using the exact rule in `MLFoldersEditor::contains`:
    /// local files strip trailing slashes in addition to normalizing path segments.
    pub fn matches_editor_entry(&self, other: &Self) -> bool {
        if self.is_local_file() && other.is_local_file() {
            self.matches(other, true, true)
        } else {
            self.matches(other, false, true)
        }
    }
}

impl From<&str> for MlUrl {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for MlUrl {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

fn split_scheme_and_authority(raw: &str) -> (String, &str) {
    if let Some(scheme_end) = raw.find("://") {
        let scheme = raw[..scheme_end].to_ascii_lowercase();
        let after_scheme = &raw[scheme_end + 3..];
        if scheme == "file" {
            // `file://` has an empty host before `/...` (e.g. `file:///path`).
            return (format!("{scheme}://"), after_scheme);
        }
        if let Some(path_start) = after_scheme.find(['/', '?', '#']) {
            let authority = &after_scheme[..path_start];
            let rest = &after_scheme[path_start..];
            (format!("{scheme}://{authority}"), rest)
        } else {
            (format!("{scheme}://{after_scheme}"), "")
        }
    } else {
        (String::new(), raw)
    }
}

fn split_query_and_fragment(rest: &str) -> (&str, &str) {
    match rest.find(['?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    }
}

fn normalize_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !stack.is_empty() && stack.last() != Some(&"..") {
                    stack.pop();
                } else if !leading_slash {
                    stack.push("..");
                }
            }
            s => stack.push(s),
        }
    }

    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') && !stack.is_empty() {
        out.push('/');
    }
    out
}

/// Trait mirroring `MLFoldersBaseModel` (`medialibrary/mlfoldersmodel.hpp`).
pub trait MlFoldersBaseModel {
    /// Returns the number of rows currently exposed by the model (`rowCount()`).
    fn row_count(&self) -> usize;

    /// Returns the MRL at `row` (`data(index(row), MLFoldersBaseModel::MRL)`).
    fn mrl_at(&self, row: usize) -> Option<&MlUrl>;

    /// Queues addition of `mrl` to the media library (`MLFoldersBaseModel::add`).
    fn add(&mut self, mrl: &MlUrl) -> VlcResult<()>;

    /// Queues removal of `mrl` from the media library (`MLFoldersBaseModel::remove`).
    fn remove(&mut self, mrl: &MlUrl) -> VlcResult<()>;

    /// Triggers reload of the folder at `row` (`MLFoldersBaseModel::reload`).
    fn reload(&mut self, row: usize) -> VlcResult<()>;
}

/// Row state stored in `MLFoldersEditor`'s underlying `QTableWidget`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlFolderRow {
    pub display_text: String,
    pub mrl: MlUrl,
    pub enabled: bool,
    pub selectable: bool,
    pub remove_icon: &'static str,
    pub remove_accessible_name: &'static str,
    pub reload_icon: &'static str,
    pub reload_accessible_name: &'static str,
}

impl MlFolderRow {
    fn from_mrl(mrl: MlUrl) -> Self {
        Self {
            display_text: mrl.to_display_string(),
            mrl,
            enabled: true,
            selectable: true,
            remove_icon: ML_FOLDERS_EDITOR_REMOVE_ICON,
            remove_accessible_name: ML_FOLDERS_EDITOR_HEADER_LABELS[1],
            reload_icon: ML_FOLDERS_EDITOR_RELOAD_ICON,
            reload_accessible_name: ML_FOLDERS_EDITOR_HEADER_LABELS[2],
        }
    }
}

/// Warning emitted by `MLFoldersEditor::handleOpFailure`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlEditorWarning {
    pub title: &'static str,
    pub message: String,
    pub operation: Option<MlFolderOperation>,
    pub url: MlUrl,
}

/// Pure-Rust port of `MLFoldersEditor` (`modules/gui/qt/widgets/native/mlfolderseditor.hpp`).
#[derive(Debug, Clone)]
pub struct MlFoldersEditor<M: MlFoldersBaseModel> {
    folders_model: Option<M>,
    new_entries: Vec<MlUrl>,
    remove_entries: Vec<MlUrl>,
    rows: Vec<MlFolderRow>,
    warnings: Vec<MlEditorWarning>,
}

impl<M: MlFoldersBaseModel> Default for MlFoldersEditor<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: MlFoldersBaseModel> MlFoldersEditor<M> {
    /// Constructs an empty `MlFoldersEditor` (`MLFoldersEditor::MLFoldersEditor`).
    pub fn new() -> Self {
        Self {
            folders_model: None,
            new_entries: Vec::new(),
            remove_entries: Vec::new(),
            rows: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Returns the horizontal header labels (`["Path", "Remove", "Reload"]`).
    pub const fn header_labels(&self) -> [&'static str; ML_FOLDERS_EDITOR_COLUMN_COUNT] {
        ML_FOLDERS_EDITOR_HEADER_LABELS
    }

    /// Returns the horizontal header minimum section size (`100`).
    pub const fn min_section_size(&self) -> u32 {
        ML_FOLDERS_EDITOR_MIN_SECTION_SIZE
    }

    /// Returns the horizontal header fixed height (`24`).
    pub const fn header_height(&self) -> u32 {
        ML_FOLDERS_EDITOR_HEADER_HEIGHT
    }

    /// Attaches a `MLFoldersBaseModel` and resets staged entries and visible rows
    /// (`MLFoldersEditor::setMLFoldersModel`).
    pub fn set_ml_folders_model(&mut self, folders_model: M) {
        self.folders_model = Some(folders_model);
        self.new_entries.clear();
        self.remove_entries.clear();
        self.reset_folders();
    }

    /// Detaches the current `MLFoldersBaseModel` and clears staged state.
    pub fn detach_ml_folders_model(&mut self) -> Option<M> {
        self.new_entries.clear();
        self.remove_entries.clear();
        self.rows.clear();
        self.folders_model.take()
    }

    /// Returns a reference to the attached model, if any.
    pub const fn model(&self) -> Option<&M> {
        self.folders_model.as_ref()
    }

    /// Returns a mutable reference to the attached model, if any.
    pub fn model_mut(&mut self) -> Option<&mut M> {
        self.folders_model.as_mut()
    }

    /// Stages a folder MRL for addition and appends a table row (`MLFoldersEditor::add`).
    pub fn add(&mut self, mrl: MlUrl) {
        self.new_entries.push(mrl.clone());
        self.new_row(mrl);
    }

    /// Verifies whether any staged entry in `m_newEntries` matches `url`
    /// (`MLFoldersEditor::contains`).
    pub fn contains(&self, url: &MlUrl) -> bool {
        self.new_entries
            .iter()
            .any(|new_entry| new_entry.matches_editor_entry(url))
    }

    /// Applies staged removals and additions to the attached model and clears
    /// pending queues (`MLFoldersEditor::commit`).
    pub fn commit(&mut self) -> VlcResult<()> {
        let remove_entries = std::mem::take(&mut self.remove_entries);
        let new_entries = std::mem::take(&mut self.new_entries);

        let Some(model) = self.folders_model.as_mut() else {
            return Err(VlcError::NoObj);
        };

        let mut failures: Vec<(MlFolderOperation, MlUrl, VlcError)> = Vec::new();

        for remove_entry in &remove_entries {
            if let Err(err) = model.remove(remove_entry) {
                failures.push((MlFolderOperation::Remove, remove_entry.clone(), err));
            }
        }

        for new_entry in &new_entries {
            if let Err(err) = model.add(new_entry) {
                failures.push((MlFolderOperation::Add, new_entry.clone(), err));
            }
        }

        self.reset_folders();

        if let Some((_, _, first_err)) = failures.first().cloned() {
            for (op, url, _) in failures {
                self.handle_op_failure(op as i32, &url);
            }
            return Err(first_err);
        }

        Ok(())
    }

    /// Slot handler for `MLFoldersBaseModel::operationFailed`
    /// (`MLFoldersEditor::handleOpFailure`).
    pub fn handle_op_failure(&mut self, operation: i32, url: &MlUrl) {
        let entry_point = url.to_display_string();
        let parsed_op = MlFolderOperation::from_i32(operation);
        let message = parsed_op
            .map(|op| op.format_failure_message(&entry_point))
            .unwrap_or_default();

        self.warnings.push(MlEditorWarning {
            title: ML_FOLDERS_EDITOR_ERROR_TITLE,
            message,
            operation: parsed_op,
            url: url.clone(),
        });
    }

    /// Rebuilds visible rows from the attached model while hiding `m_removeEntries`
    /// and appending `m_newEntries` (`MLFoldersEditor::resetFolders`).
    pub fn reset_folders(&mut self) {
        self.rows.clear();

        let model_mrls: Vec<MlUrl> = match self.folders_model.as_ref() {
            Some(model) => (0..model.row_count())
                .filter_map(|i| model.mrl_at(i).cloned())
                .collect(),
            None => Vec::new(),
        };

        for url in model_mrls {
            if !self.remove_entries.contains(&url) {
                self.new_row(url);
            }
        }

        let pending_new = self.new_entries.clone();
        for new_entry in pending_new {
            self.new_row(new_entry);
        }
    }

    /// Appends a new table row for `mrl` (`MLFoldersEditor::newRow`).
    fn new_row(&mut self, mrl: MlUrl) {
        self.rows.push(MlFolderRow::from_mrl(mrl));
    }

    /// Removes the entry matching `mrl` (`MLFoldersEditor::removeMrlEntry`).
    ///
    /// Returns `true` if a matching row was found and removed.
    pub fn remove_mrl_entry(&mut self, mrl: &MlUrl) -> bool {
        if let Some(row) = self.rows.iter().position(|r| &r.mrl == mrl) {
            return self.mark_removed(row).is_ok();
        }
        false
    }

    /// Returns all currently displayed rows.
    pub fn rows(&self) -> &[MlFolderRow] {
        &self.rows
    }

    /// Returns the number of rows currently displayed in the editor table.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns the MRL stored at `row` (`MLFoldersEditor::url`).
    pub fn url(&self, row: usize) -> Option<&MlUrl> {
        self.rows.get(row).map(|r| &r.mrl)
    }

    /// Marks the entry at `row` as removed (`MLFoldersEditor::markRemoved`).
    ///
    /// If the entry was newly staged in `m_newEntries`, it is cancelled from
    /// `m_newEntries`; otherwise it is appended to `m_removeEntries`.
    pub fn mark_removed(&mut self, row: usize) -> VlcResult<()> {
        let Some(mrl) = self.url(row).cloned() else {
            return Err(VlcError::InvalidArg(format!("row {row} out of bounds")));
        };

        if let Some(index) = self.new_entries.iter().position(|entry| entry == &mrl) {
            self.new_entries.remove(index);
        } else {
            self.remove_entries.push(mrl);
        }

        self.rows.remove(row);
        Ok(())
    }

    /// Requests a reload of `row` on the underlying model (`MLFoldersEditor::reloadUrl`).
    ///
    /// Does nothing if the entry is currently staged in `m_newEntries` or
    /// `m_removeEntries`.
    pub fn reload_url(&mut self, row: usize) -> VlcResult<()> {
        let Some(mrl) = self.url(row).cloned() else {
            return Err(VlcError::InvalidArg(format!("row {row} out of bounds")));
        };

        if self.new_entries.contains(&mrl) || self.remove_entries.contains(&mrl) {
            return Ok(());
        }

        let Some(model) = self.folders_model.as_mut() else {
            return Err(VlcError::NoObj);
        };

        model.reload(row)
    }

    /// Returns the pending additions staged for the next `commit`.
    pub fn new_entries(&self) -> &[MlUrl] {
        &self.new_entries
    }

    /// Returns the pending removals staged for the next `commit`.
    pub fn remove_entries(&self) -> &[MlUrl] {
        &self.remove_entries
    }

    /// Returns recorded operation failure warnings.
    pub fn warnings(&self) -> &[MlEditorWarning] {
        &self.warnings
    }

    /// Drains and returns all recorded operation failure warnings.
    pub fn take_warnings(&mut self) -> Vec<MlEditorWarning> {
        std::mem::take(&mut self.warnings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockFoldersModel {
        entries: Vec<MlUrl>,
        reloaded_rows: Vec<usize>,
        fail_add_on: Option<String>,
    }

    impl MlFoldersBaseModel for MockFoldersModel {
        fn row_count(&self) -> usize {
            self.entries.len()
        }

        fn mrl_at(&self, row: usize) -> Option<&MlUrl> {
            self.entries.get(row)
        }

        fn add(&mut self, mrl: &MlUrl) -> VlcResult<()> {
            if self.fail_add_on.as_deref() == Some(mrl.as_str()) {
                return Err(VlcError::Generic("cannot add folder".to_string()));
            }
            if !self.entries.contains(mrl) {
                self.entries.push(mrl.clone());
            }
            Ok(())
        }

        fn remove(&mut self, mrl: &MlUrl) -> VlcResult<()> {
            self.entries.retain(|e| e != mrl);
            Ok(())
        }

        fn reload(&mut self, row: usize) -> VlcResult<()> {
            if row >= self.entries.len() {
                return Err(VlcError::InvalidArg("row out of range".to_string()));
            }
            self.reloaded_rows.push(row);
            Ok(())
        }
    }

    #[test]
    fn contains_normalizes_local_file_and_network_urls() {
        let mut editor: MlFoldersEditor<MockFoldersModel> = MlFoldersEditor::new();
        assert_eq!(editor.header_labels(), ["Path", "Remove", "Reload"]);
        assert_eq!(editor.min_section_size(), 100);
        assert_eq!(editor.header_height(), 24);

        editor.add(MlUrl::new("file:///home/user/Music/"));
        editor.add(MlUrl::new("smb://server/share/media/"));

        assert!(editor.contains(&MlUrl::new("file:///home/user/sub/../Music")));
        assert!(editor.contains(&MlUrl::new("file:///home/user/Music")));
        assert!(!editor.contains(&MlUrl::new("file:///home/user/Videos")));

        // Non-local URLs normalize segments without stripping trailing slashes.
        assert!(editor.contains(&MlUrl::new("smb://server/share/sub/../media/")));
        assert!(!editor.contains(&MlUrl::new("smb://server/share/media")));
    }

    #[test]
    fn stage_remove_and_commit_updates_model_and_resets_queues() {
        let model = MockFoldersModel {
            entries: vec![
                MlUrl::new("file:///media/movies"),
                MlUrl::new("file:///media/music"),
            ],
            ..Default::default()
        };

        let mut editor = MlFoldersEditor::new();
        editor.set_ml_folders_model(model);
        assert_eq!(editor.row_count(), 2);
        assert_eq!(editor.rows()[0].display_text, "/media/movies");

        // Stage a new folder, then cancel it before commit.
        editor.add(MlUrl::new("file:///media/temp"));
        assert_eq!(editor.row_count(), 3);
        assert_eq!(editor.new_entries().len(), 1);
        editor.mark_removed(2).unwrap();
        assert!(editor.new_entries().is_empty());
        assert!(editor.remove_entries().is_empty());
        assert_eq!(editor.row_count(), 2);

        // Stage removal of an existing folder and addition of a new one.
        editor.mark_removed(0).unwrap();
        editor.add(MlUrl::new("file:///media/podcasts"));
        assert_eq!(editor.remove_entries(), &[MlUrl::new("file:///media/movies")]);
        assert_eq!(editor.new_entries(), &[MlUrl::new("file:///media/podcasts")]);

        // Reload on a staged addition is a no-op; reload on an existing entry delegates.
        editor.reload_url(1).unwrap();
        assert!(editor.model().unwrap().reloaded_rows.is_empty());
        editor.reload_url(0).unwrap();
        assert_eq!(editor.model().unwrap().reloaded_rows, vec![0]);

        editor.commit().unwrap();
        assert!(editor.new_entries().is_empty());
        assert!(editor.remove_entries().is_empty());
        assert_eq!(
            editor.model().unwrap().entries,
            vec![
                MlUrl::new("file:///media/music"),
                MlUrl::new("file:///media/podcasts"),
            ]
        );
        assert_eq!(editor.row_count(), 2);
    }

    #[test]
    fn handle_op_failure_formats_all_operations_and_records_warnings() {
        let mut editor = MlFoldersEditor::new();
        editor.set_ml_folders_model(MockFoldersModel {
            fail_add_on: Some("file:///bad/path".to_string()),
            ..Default::default()
        });

        editor.add(MlUrl::new("file:///bad/path"));
        assert!(editor.commit().is_err());

        editor.handle_op_failure(MlFolderOperation::Remove as i32, &MlUrl::new("file:///a"));
        editor.handle_op_failure(MlFolderOperation::Ban as i32, &MlUrl::new("file:///b"));
        editor.handle_op_failure(MlFolderOperation::Unban as i32, &MlUrl::new("file:///c"));

        let warnings = editor.take_warnings();
        assert_eq!(warnings.len(), 4);
        assert_eq!(warnings[0].title, "Medialibrary error");
        assert_eq!(warnings[0].message, "Failed to add \"/bad/path\"");
        assert_eq!(warnings[1].message, "Failed to remove \"/a\"");
        assert_eq!(warnings[2].message, "Failed to ban \"/b\"");
        assert_eq!(warnings[3].message, "Failed to unban \"/c\"");
    }
}
