//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/widgets/native/mlfolderseditor.cpp`
//! (and its paired header `mlfolderseditor.hpp` / helper `urlToDisplayString`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/widgets/native/mlfolderseditor.cpp`
//! - Copyright (C) 2021 the VideoLAN team
//! - Author: Prince Gupta <guptaprince8832@gmail.com>
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)
//!
//! Provides `MLFoldersEditor`, a 3-column (`Path`, `Remove`, `Reload`) staged
//! editor for MediaLibrary folder entry points backed by an `MlFoldersBaseModel`
//! implementation, supporting pending additions/removals, local-file URL
//! matching, reload suppression for staged entries, commit/reset lifecycle, and
//! operation-failure warning formatting.

#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// Number of columns in `MLFoldersEditor` (`Path`, `Remove`, `Reload`).
pub const COLUMN_COUNT: usize = 3;
/// Column index for the displayed folder path/MRL.
pub const COLUMN_PATH: usize = 0;
/// Column index for the row removal button.
pub const COLUMN_REMOVE: usize = 1;
/// Column index for the row reload button.
pub const COLUMN_RELOAD: usize = 2;

/// Horizontal header labels configured by `MLFoldersEditor::MLFoldersEditor`.
pub const HORIZONTAL_HEADER_LABELS: [&str; COLUMN_COUNT] = ["Path", "Remove", "Reload"];
/// Minimum section size in pixels (`horizontalHeader()->setMinimumSectionSize(100)`).
pub const HEADER_MINIMUM_SECTION_SIZE: u32 = 100;
/// Fixed header height in pixels (`horizontalHeader()->setFixedHeight(24)`).
pub const HEADER_FIXED_HEIGHT: u32 = 24;
/// Action button width/height in pixels (`pb->setFixedSize(18, 18)`).
pub const ACTION_BUTTON_WIDTH: u32 = 18;
pub const ACTION_BUTTON_HEIGHT: u32 = 18;

/// Icon text and accessible name for the remove column button.
pub const REMOVE_BUTTON_ICON: &str = "-";
pub const REMOVE_BUTTON_LABEL: &str = "Remove";

/// Icon text and accessible name for the reload column button.
pub const RELOAD_BUTTON_ICON: &str = "⟳";
pub const RELOAD_BUTTON_LABEL: &str = "Reload";

/// Dialog title used on medialibrary folder operation failures.
pub const MEDIALIBRARY_ERROR_TITLE: &str = "Medialibrary error";

/// Header resize policy mirroring `QHeaderView::ResizeMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HeaderResizeMode {
    Interactive,
    Fixed,
    Stretch,
    ResizeToContents,
}

/// Folder model operations mirroring `MLFoldersBaseModel::Operation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlFoldersOperation {
    Add,
    Remove,
    Ban,
    Unban,
}

/// Model data roles mirroring `MLFoldersBaseModel::Roles`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlFoldersRole {
    Banned,
    DisplayUrl,
    Mrl,
}

/// Action bound to a per-row button in `MLFoldersEditor::newRow`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RowButtonAction {
    MarkRemoved,
    ReloadUrl,
}

/// Item interaction flags mirroring `Qt::ItemFlags` used for column 0.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TableItemFlags {
    pub enabled: bool,
    pub selectable: bool,
}

impl TableItemFlags {
    /// `Qt::ItemIsEnabled | Qt::ItemIsSelectable`.
    pub const PATH_CELL: Self = Self {
        enabled: true,
        selectable: true,
    };
}

impl Default for TableItemFlags {
    fn default() -> Self {
        Self::PATH_CELL
    }
}

/// Specification of a cell button widget (`QPushButton` inside `QBoxLayout`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonWidgetSpec {
    pub column: usize,
    pub icon: String,
    pub accessible_name: String,
    pub width: u32,
    pub height: u32,
    pub action: RowButtonAction,
}

/// Horizontal table header configuration for `MLFoldersEditor`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TableHeaderConfig {
    pub labels: [String; COLUMN_COUNT],
    pub minimum_section_size: u32,
    pub column_0_resize_mode: HeaderResizeMode,
    pub fixed_height: u32,
}

impl Default for TableHeaderConfig {
    fn default() -> Self {
        Self {
            labels: [
                HORIZONTAL_HEADER_LABELS[0].to_owned(),
                HORIZONTAL_HEADER_LABELS[1].to_owned(),
                HORIZONTAL_HEADER_LABELS[2].to_owned(),
            ],
            minimum_section_size: HEADER_MINIMUM_SECTION_SIZE,
            column_0_resize_mode: HeaderResizeMode::Stretch,
            fixed_height: HEADER_FIXED_HEIGHT,
        }
    }
}

/// Warning notification emitted by `MLFoldersEditor::handleOpFailure`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WarningDialog {
    pub title: String,
    pub message: String,
}

/// Parsed URL / MRL mirroring the subset of `QUrl` used by `MLFoldersEditor` and `mlhelper`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct MrlUrl {
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl MrlUrl {
    /// Parses a URI/MRL string (such as `file:///path/to/dir`, `smb://host/share`,
    /// or a local filesystem path).
    pub fn parse(raw: &str) -> VlcResult<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty MRL URL".to_owned()));
        }

        // Handle bare Windows drive paths (e.g. `C:\Music` or `C:/Music`) as local files.
        if is_windows_drive_path(trimmed) {
            return Self::from_local_file(trimmed);
        }

        // Split fragment (`#...`) and query (`?...`) first.
        let (before_frag, fragment) = match trimmed.split_once('#') {
            Some((head, frag)) => (head, Some(frag.to_owned())),
            None => (trimmed, None),
        };
        let (before_query, query) = match before_frag.split_once('?') {
            Some((head, q)) => (head, Some(q.to_owned())),
            None => (before_frag, None),
        };

        if let Some((scheme_part, rest)) = before_query.split_once("://") {
            let scheme = scheme_part.to_ascii_lowercase();
            let (authority, path) = if rest.starts_with('/') {
                (String::new(), rest.to_owned())
            } else if let Some(slash_idx) = rest.find('/') {
                (rest[..slash_idx].to_owned(), rest[slash_idx..].to_owned())
            } else {
                (rest.to_owned(), String::new())
            };

            Ok(Self {
                scheme,
                authority,
                path,
                query,
                fragment,
            })
        } else if before_query.starts_with('/') || before_query.starts_with('\\') {
            let mut url = Self::from_local_file(before_query)?;
            url.query = query;
            url.fragment = fragment;
            Ok(url)
        } else if let Some((scheme_part, path_part)) = before_query.split_once(':') {
            if !scheme_part.is_empty()
                && scheme_part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            {
                Ok(Self {
                    scheme: scheme_part.to_ascii_lowercase(),
                    authority: String::new(),
                    path: path_part.to_owned(),
                    query,
                    fragment,
                })
            } else {
                Self::from_local_file(trimmed)
            }
        } else {
            Self::from_local_file(trimmed)
        }
    }

    /// Constructs a `file://` URL from a local filesystem path, mirroring `QUrl::fromLocalFile`.
    pub fn from_local_file(path: &str) -> VlcResult<Self> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty local file path".to_owned()));
        }

        let slashed = trimmed.replace('\\', "/");
        let normalized_path = if is_windows_drive_path(&slashed) && !slashed.starts_with('/') {
            format!("/{slashed}")
        } else {
            slashed
        };

        Ok(Self {
            scheme: "file".to_owned(),
            authority: String::new(),
            path: normalized_path,
            query: None,
            fragment: None,
        })
    }

    /// Returns `true` when this URL uses the `file` scheme (`QUrl::isLocalFile`).
    pub fn is_local_file(&self) -> bool {
        self.scheme.eq_ignore_ascii_case("file")
    }

    /// Converts a `file://` URL to a local filesystem path (`QUrl::toLocalFile`).
    pub fn to_local_file(&self) -> Option<String> {
        if !self.is_local_file() {
            return None;
        }
        let bytes = self.path.as_bytes();
        if bytes.len() >= 3
            && bytes[0] == b'/'
            && bytes[1].is_ascii_alphabetic()
            && bytes[2] == b':'
        {
            Some(self.path[1..].to_owned())
        } else {
            Some(self.path.clone())
        }
    }

    /// Returns a copy normalized with `StripTrailingSlash` and/or `NormalizePathSegments`.
    pub fn normalized(&self, strip_trailing_slash: bool, normalize_path_segments: bool) -> Self {
        let mut path = if normalize_path_segments {
            normalize_url_path_segments(&self.path)
        } else {
            self.path.clone()
        };

        if strip_trailing_slash {
            path = strip_url_trailing_slash(&path);
        }

        Self {
            scheme: self.scheme.to_ascii_lowercase(),
            authority: self.authority.clone(),
            path,
            query: self.query.clone(),
            fragment: self.fragment.clone(),
        }
    }

    /// Compares two URLs under `QUrl::matches` formatting options used in `MLFoldersEditor::contains`.
    pub fn matches(
        &self,
        other: &Self,
        strip_trailing_slash: bool,
        normalize_path_segments: bool,
    ) -> bool {
        self.normalized(strip_trailing_slash, normalize_path_segments)
            == other.normalized(strip_trailing_slash, normalize_path_segments)
    }

    /// Formats the URL similarly to `QUrl::toDisplayString` with optional
    /// `RemovePassword`, `PreferLocalFile`, and `NormalizePathSegments`.
    pub fn to_display_string(
        &self,
        remove_password: bool,
        prefer_local_file: bool,
        normalize_path_segments: bool,
    ) -> String {
        let work = self.normalized(false, normalize_path_segments);
        if prefer_local_file
            && work.is_local_file()
            && (work.authority.is_empty() || work.authority.eq_ignore_ascii_case("localhost"))
            && work.query.is_none()
            && work.fragment.is_none()
        {
            if let Some(local) = work.to_local_file() {
                return local;
            }
        }

        let authority = if remove_password {
            strip_authority_password(&work.authority)
        } else {
            work.authority.clone()
        };

        let mut out = String::new();
        if !work.scheme.is_empty() {
            out.push_str(&work.scheme);
            out.push_str("://");
            out.push_str(&authority);
        } else if !authority.is_empty() {
            out.push_str("//");
            out.push_str(&authority);
        }
        out.push_str(&work.path);
        if let Some(q) = &work.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = &work.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

impl fmt::Display for MrlUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_display_string(false, false, false))
    }
}

/// Mirrors `urlToDisplayString(const QUrl &url)` from `medialibrary/mlhelper.cpp`:
/// formats with `RemovePassword | PreferLocalFile | NormalizePathSegments` and converts
/// local file separators to native separators.
pub fn url_to_display_string(url: &MrlUrl) -> String {
    let display = url.to_display_string(true, true, true);
    if url.is_local_file() {
        to_native_separators(&display)
    } else {
        display
    }
}

/// Trait representing the upstream `MLFoldersBaseModel` interface consumed by `MLFoldersEditor`.
pub trait MlFoldersBaseModel {
    /// Returns the number of committed folder entries (`rowCount()`).
    fn row_count(&self) -> usize;

    /// Returns the `MRL` role URL for `row` (`data(index(row), MLFoldersBaseModel::MRL).toUrl()`).
    fn mrl_at(&self, row: usize) -> Option<MrlUrl>;

    /// Removes a committed folder entry (`remove(const QUrl &mrl)`).
    fn remove(&mut self, mrl: &MrlUrl);

    /// Adds a folder entry (`add(const QUrl &mrl)`).
    fn add(&mut self, mrl: &MrlUrl);

    /// Reloads the entry at `row` (`reload(const int row)`).
    fn reload(&mut self, row: usize);
}

/// In-memory reference implementation of `MlFoldersBaseModel` for standalone use and testing.
#[derive(Debug, Default, Clone)]
pub struct MemoryMlFoldersModel {
    entries: Vec<MrlUrl>,
    reloaded_rows: Vec<usize>,
    operations_log: Vec<(MlFoldersOperation, MrlUrl)>,
}

impl MemoryMlFoldersModel {
    pub fn new(entries: Vec<MrlUrl>) -> Self {
        Self {
            entries,
            reloaded_rows: Vec::new(),
            operations_log: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[MrlUrl] {
        &self.entries
    }

    pub fn reloaded_rows(&self) -> &[usize] {
        &self.reloaded_rows
    }

    pub fn operations_log(&self) -> &[(MlFoldersOperation, MrlUrl)] {
        &self.operations_log
    }
}

impl MlFoldersBaseModel for MemoryMlFoldersModel {
    fn row_count(&self) -> usize {
        self.entries.len()
    }

    fn mrl_at(&self, row: usize) -> Option<MrlUrl> {
        self.entries.get(row).cloned()
    }

    fn remove(&mut self, mrl: &MrlUrl) {
        self.operations_log
            .push((MlFoldersOperation::Remove, mrl.clone()));
        self.entries.retain(|existing| existing != mrl);
    }

    fn add(&mut self, mrl: &MrlUrl) {
        self.operations_log
            .push((MlFoldersOperation::Add, mrl.clone()));
        if !self.entries.contains(mrl) {
            self.entries.push(mrl.clone());
        }
    }

    fn reload(&mut self, row: usize) {
        if row < self.entries.len() {
            self.reloaded_rows.push(row);
        }
    }
}

/// A single row in the `MLFoldersEditor` 3-column table widget.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EditorRow {
    pub display_text: String,
    pub mrl: MrlUrl,
    pub flags: TableItemFlags,
    pub remove_button: ButtonWidgetSpec,
    pub reload_button: ButtonWidgetSpec,
}

/// Pure-Rust port of `MLFoldersEditor` (`QTableWidget` subclass managing staged
/// medialibrary folder additions, removals, reloads, and commit/reset state).
pub struct MLFoldersEditor {
    header: TableHeaderConfig,
    folders_model: Option<Rc<RefCell<dyn MlFoldersBaseModel>>>,
    new_entries: Vec<MrlUrl>,
    remove_entries: Vec<MrlUrl>,
    rows: Vec<EditorRow>,
    warnings: Vec<WarningDialog>,
}

impl Default for MLFoldersEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl MLFoldersEditor {
    /// Constructs a 0-row, 3-column `MLFoldersEditor` with upstream header settings.
    pub fn new() -> Self {
        Self {
            header: TableHeaderConfig::default(),
            folders_model: None,
            new_entries: Vec::new(),
            remove_entries: Vec::new(),
            rows: Vec::new(),
            warnings: Vec::new(),
        }
    }

    /// Returns the horizontal header configuration.
    pub fn header(&self) -> &TableHeaderConfig {
        &self.header
    }

    /// Returns the current number of visible table rows (`rowCount()`).
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Returns the fixed column count (`3`).
    pub fn column_count(&self) -> usize {
        COLUMN_COUNT
    }

    /// Returns all rendered table rows.
    pub fn rows(&self) -> &[EditorRow] {
        &self.rows
    }

    /// Returns staged additions waiting for `commit()`.
    pub fn new_entries(&self) -> &[MrlUrl] {
        &self.new_entries
    }

    /// Returns staged removals waiting for `commit()`.
    pub fn remove_entries(&self) -> &[MrlUrl] {
        &self.remove_entries
    }

    /// Returns warning dialogs recorded by `handle_op_failure`.
    pub fn warnings(&self) -> &[WarningDialog] {
        &self.warnings
    }

    /// Clears recorded warning dialogs.
    pub fn clear_warnings(&mut self) {
        self.warnings.clear();
    }

    /// Binds a new `MLFoldersBaseModel`, clears staged additions/removals, and
    /// rebuilds table rows (`setMLFoldersModel`).
    pub fn set_ml_folders_model(
        &mut self,
        folders_model: Option<Rc<RefCell<dyn MlFoldersBaseModel>>>,
    ) {
        self.folders_model = folders_model;
        self.new_entries.clear();
        self.remove_entries.clear();
        self.reset_folders();
    }

    /// Stages a new folder MRL and appends a corresponding table row (`add`).
    pub fn add(&mut self, mrl: MrlUrl) {
        self.new_entries.push(mrl.clone());
        self.new_row(mrl);
    }

    /// Checks whether `url` matches any staged entry in `m_newEntries` (`contains`).
    ///
    /// When both `new_entry` and `url` are local files, compares with both
    /// `StripTrailingSlash` and `NormalizePathSegments`; otherwise compares with
    /// `NormalizePathSegments` only.
    pub fn contains(&self, url: &MrlUrl) -> bool {
        for new_entry in &self.new_entries {
            if new_entry.is_local_file() && url.is_local_file() {
                if new_entry.matches(url, true, true) {
                    return true;
                }
            } else if new_entry.matches(url, false, true) {
                return true;
            }
        }
        false
    }

    /// Applies staged removals followed by staged additions to the bound model,
    /// then clears both staging lists (`commit`).
    pub fn commit(&mut self) {
        if let Some(model_rc) = &self.folders_model {
            let mut model = model_rc.borrow_mut();
            for remove_entry in &self.remove_entries {
                model.remove(remove_entry);
            }
            for new_entry in &self.new_entries {
                model.add(new_entry);
            }
        }
        self.remove_entries.clear();
        self.new_entries.clear();
    }

    /// Handles a failed medialibrary operation by formatting and recording a
    /// `"Medialibrary error"` warning dialog (`handleOpFailure`).
    pub fn handle_op_failure(
        &mut self,
        operation: MlFoldersOperation,
        url: &MrlUrl,
    ) -> WarningDialog {
        let entry_point = url_to_display_string(url);
        let message = match operation {
            MlFoldersOperation::Add => format!("Failed to add \"{entry_point}\""),
            MlFoldersOperation::Remove => format!("Failed to remove \"{entry_point}\""),
            MlFoldersOperation::Ban => format!("Failed to ban \"{entry_point}\""),
            MlFoldersOperation::Unban => format!("Failed to unban \"{entry_point}\""),
        };
        let warning = WarningDialog {
            title: MEDIALIBRARY_ERROR_TITLE.to_owned(),
            message,
        };
        self.warnings.push(warning.clone());
        warning
    }

    /// Rebuilds visible rows from the bound model (excluding entries staged for
    /// removal) followed by staged new entries (`resetFolders`).
    pub fn reset_folders(&mut self) {
        self.rows.clear();

        let model_urls: Vec<MrlUrl> = if let Some(model_rc) = &self.folders_model {
            let model = model_rc.borrow();
            let count = model.row_count();
            let mut collected = Vec::with_capacity(count);
            for i in 0..count {
                if let Some(url) = model.mrl_at(i) {
                    if !self.remove_entries.contains(&url) {
                        collected.push(url);
                    }
                }
            }
            collected
        } else {
            Vec::new()
        };

        for url in model_urls {
            self.new_row(url);
        }

        let staged_new = self.new_entries.clone();
        for new_entry in staged_new {
            self.new_row(new_entry);
        }
    }

    /// Appends a row with column 0 display text/MRL and columns 1..2 action buttons (`newRow`).
    fn new_row(&mut self, mrl: MrlUrl) {
        let display_text = url_to_display_string(&mrl);
        self.rows.push(EditorRow {
            display_text,
            mrl,
            flags: TableItemFlags::PATH_CELL,
            remove_button: ButtonWidgetSpec {
                column: COLUMN_REMOVE,
                icon: REMOVE_BUTTON_ICON.to_owned(),
                accessible_name: REMOVE_BUTTON_LABEL.to_owned(),
                width: ACTION_BUTTON_WIDTH,
                height: ACTION_BUTTON_HEIGHT,
                action: RowButtonAction::MarkRemoved,
            },
            reload_button: ButtonWidgetSpec {
                column: COLUMN_RELOAD,
                icon: RELOAD_BUTTON_ICON.to_owned(),
                accessible_name: RELOAD_BUTTON_LABEL.to_owned(),
                width: ACTION_BUTTON_WIDTH,
                height: ACTION_BUTTON_HEIGHT,
                action: RowButtonAction::ReloadUrl,
            },
        });
    }

    /// Returns the `MrlUrl` stored in `Qt::UserRole` at `(row, 0)` (`url`).
    pub fn url(&self, row: usize) -> Option<&MrlUrl> {
        self.rows.get(row).map(|r| &r.mrl)
    }

    /// Marks `row` as removed (`markRemoved`):
    /// - if the row's MRL was staged in `m_newEntries`, unstages it directly;
    /// - otherwise appends it to `m_removeEntries`;
    /// - removes `row` from the visible table.
    pub fn mark_removed(&mut self, row: usize) {
        let Some(mrl) = self.url(row).cloned() else {
            return;
        };

        if let Some(index) = self.new_entries.iter().position(|entry| entry == &mrl) {
            self.new_entries.remove(index);
        } else {
            self.remove_entries.push(mrl);
        }

        self.rows.remove(row);
    }

    /// Requests a reload of `row` on the bound model unless its MRL is pending
    /// addition or removal (`reloadUrl`).
    pub fn reload_url(&mut self, row: usize) {
        let Some(mrl) = self.url(row).cloned() else {
            return;
        };

        if self.new_entries.contains(&mrl) || self.remove_entries.contains(&mrl) {
            return;
        }

        if let Some(model_rc) = &self.folders_model {
            model_rc.borrow_mut().reload(row);
        }
    }

    /// Invokes the button action attached to `(row, column)`.
    pub fn trigger_row_button(&mut self, row: usize, column: usize) {
        match column {
            COLUMN_REMOVE => self.mark_removed(row),
            COLUMN_RELOAD => self.reload_url(row),
            _ => {}
        }
    }
}

fn is_windows_drive_path(s: &str) -> bool {
    let bytes = s.as_bytes();
    let offset = usize::from(bytes.first() == Some(&b'/'));
    bytes.len() >= offset + 2
        && bytes[offset].is_ascii_alphabetic()
        && bytes[offset + 1] == b':'
        && (bytes.len() == offset + 2
            || bytes[offset + 2] == b'/'
            || bytes[offset + 2] == b'\\')
}

fn normalize_url_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    let leading_slash = path.starts_with('/');
    let keep_trailing = path.ends_with('/')
        || path == "."
        || path == ".."
        || path.ends_with("/.")
        || path.ends_with("/..");

    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                let protect_drive = stack.len() == 1
                    && stack[0].len() == 2
                    && stack[0].as_bytes()[0].is_ascii_alphabetic()
                    && stack[0].as_bytes()[1] == b':';
                if !protect_drive {
                    stack.pop();
                }
            }
            other => stack.push(other),
        }
    }

    if stack.is_empty() {
        return if leading_slash {
            "/".to_owned()
        } else {
            String::new()
        };
    }

    let mut out = String::with_capacity(path.len());
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if keep_trailing && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn strip_url_trailing_slash(path: &str) -> String {
    if path.len() <= 1 {
        return path.to_owned();
    }
    // Preserve Windows drive root `/C:/` or `C:/`.
    let bytes = path.as_bytes();
    let is_drive_root = (bytes.len() == 4
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && bytes[3] == b'/')
        || (bytes.len() == 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'/');
    if is_drive_root {
        return path.to_owned();
    }
    path.strip_suffix('/').unwrap_or(path).to_owned()
}

fn strip_authority_password(authority: &str) -> String {
    match authority.split_once('@') {
        Some((userinfo, host)) => {
            let user = match userinfo.split_once(':') {
                Some((u, _pass)) => u,
                None => userinfo,
            };
            format!("{user}@{host}")
        }
        None => authority.to_owned(),
    }
}

fn to_native_separators(path: &str) -> String {
    if std::path::MAIN_SEPARATOR == '\\' {
        path.replace('/', "\\")
    } else {
        path.replace('\\', "/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_defaults_and_row_layout_match_upstream() {
        let mut editor = MLFoldersEditor::new();
        assert_eq!(editor.row_count(), 0);
        assert_eq!(editor.column_count(), 3);
        assert_eq!(
            editor.header().labels,
            ["Path".to_owned(), "Remove".to_owned(), "Reload".to_owned()]
        );
        assert_eq!(editor.header().minimum_section_size, 100);
        assert_eq!(editor.header().column_0_resize_mode, HeaderResizeMode::Stretch);
        assert_eq!(editor.header().fixed_height, 24);

        let mrl = MrlUrl::parse("file:///media/music/").unwrap();
        editor.add(mrl.clone());
        assert_eq!(editor.row_count(), 1);
        let row = &editor.rows()[0];
        assert_eq!(row.mrl, mrl);
        assert_eq!(row.flags, TableItemFlags::PATH_CELL);
        assert_eq!(row.remove_button.column, COLUMN_REMOVE);
        assert_eq!(row.remove_button.icon, "-");
        assert_eq!(row.remove_button.accessible_name, "Remove");
        assert_eq!((row.remove_button.width, row.remove_button.height), (18, 18));
        assert_eq!(row.reload_button.column, COLUMN_RELOAD);
        assert_eq!(row.reload_button.icon, "⟳");
        assert_eq!(row.reload_button.accessible_name, "Reload");
    }

    #[test]
    fn contains_normalizes_local_and_nonlocal_urls() {
        let mut editor = MLFoldersEditor::new();
        editor.add(MrlUrl::parse("file:///home/user/./Music/../Videos/").unwrap());
        editor.add(MrlUrl::parse("smb://user:secret@nas.local/media/shows/").unwrap());

        // Local files match with StripTrailingSlash | NormalizePathSegments.
        assert!(editor.contains(&MrlUrl::parse("file:///home/user/Videos").unwrap()));
        assert!(editor.contains(&MrlUrl::parse("file:///home/user/Videos/").unwrap()));
        assert!(!editor.contains(&MrlUrl::parse("file:///home/user/Music").unwrap()));

        // Non-local URLs match with NormalizePathSegments only (trailing slash matters).
        assert!(editor.contains(&MrlUrl::parse("smb://user:secret@nas.local/media/./shows/").unwrap()));
        assert!(!editor.contains(&MrlUrl::parse("smb://user:secret@nas.local/media/shows").unwrap()));
    }

    #[test]
    fn staging_mark_removed_reload_and_commit_flow() {
        let existing_a = MrlUrl::parse("file:///media/a").unwrap();
        let existing_b = MrlUrl::parse("file:///media/b").unwrap();
        let staged_c = MrlUrl::parse("file:///media/c").unwrap();
        let staged_d = MrlUrl::parse("file:///media/d").unwrap();

        let model = Rc::new(RefCell::new(MemoryMlFoldersModel::new(vec![
            existing_a.clone(),
            existing_b.clone(),
        ])));

        let mut editor = MLFoldersEditor::new();
        editor.set_ml_folders_model(Some(model.clone()));
        assert_eq!(editor.row_count(), 2);

        editor.add(staged_c.clone());
        editor.add(staged_d.clone());
        assert_eq!(editor.row_count(), 4);

        // Reloading a staged entry is suppressed; reloading a committed entry delegates to model.
        editor.reload_url(2);
        assert!(model.borrow().reloaded_rows().is_empty());
        editor.reload_url(1);
        assert_eq!(model.borrow().reloaded_rows(), &[1]);

        // Removing a staged entry unstages it without adding to remove_entries.
        editor.mark_removed(2);
        assert_eq!(editor.new_entries(), std::slice::from_ref(&staged_d));
        assert!(editor.remove_entries().is_empty());

        // Removing a committed entry queues it in remove_entries.
        editor.mark_removed(0);
        assert_eq!(editor.remove_entries(), std::slice::from_ref(&existing_a));

        // Resetting preserves staged additions and hides staged removals.
        editor.reset_folders();
        assert_eq!(editor.row_count(), 2);
        assert_eq!(editor.url(0), Some(&existing_b));
        assert_eq!(editor.url(1), Some(&staged_d));

        // Commit applies removals then additions and clears staging buffers.
        editor.commit();
        assert!(editor.new_entries().is_empty());
        assert!(editor.remove_entries().is_empty());
        assert_eq!(model.borrow().entries(), &[existing_b, staged_d]);
    }

    #[test]
    fn op_failure_formats_warning_and_strips_password() {
        let mut editor = MLFoldersEditor::new();
        let url = MrlUrl::parse("smb://alice:hunter2@server.local/share/./films").unwrap();

        let w_add = editor.handle_op_failure(MlFoldersOperation::Add, &url);
        let w_rem = editor.handle_op_failure(MlFoldersOperation::Remove, &url);
        let w_ban = editor.handle_op_failure(MlFoldersOperation::Ban, &url);
        let w_unban = editor.handle_op_failure(MlFoldersOperation::Unban, &url);

        assert_eq!(w_add.title, "Medialibrary error");
        assert_eq!(
            w_add.message,
            "Failed to add \"smb://alice@server.local/share/films\""
        );
        assert_eq!(
            w_rem.message,
            "Failed to remove \"smb://alice@server.local/share/films\""
        );
        assert_eq!(
            w_ban.message,
            "Failed to ban \"smb://alice@server.local/share/films\""
        );
        assert_eq!(
            w_unban.message,
            "Failed to unban \"smb://alice@server.local/share/films\""
        );
        assert_eq!(editor.warnings().len(), 4);
    }
}
