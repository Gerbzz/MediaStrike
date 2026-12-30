//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlfoldersmodel.hpp`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version.
//!
//! This module provides pure-Rust models corresponding to `MLFoldersBaseModel`,
//! `MLFoldersModel`, and `MLBannedFoldersModel`, along with their Qt item-model
//! roles, operation kinds, entry-point records, and media-library event handling.

use std::collections::HashMap;

use crate::prelude::*;

/// Qt `Qt::DisplayRole` numeric constant (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Qt `Qt::UserRole` numeric constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Item data roles exposed by `MLFoldersBaseModel` (`MLFoldersBaseModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum Roles {
    /// Whether the folder entry point is currently banned (`Qt::UserRole + 1`).
    Banned = QT_USER_ROLE + 1,
    /// Human-readable display URL (`Qt::UserRole + 2`).
    DisplayUrl = QT_USER_ROLE + 2,
    /// Raw Media Resource Locator (`Qt::UserRole + 3`).
    Mrl = QT_USER_ROLE + 3,
}

impl Roles {
    /// Converts a raw integer role code into a [`Roles`] variant if known.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            x if x == Self::Banned as i32 => Some(Self::Banned),
            x if x == Self::DisplayUrl as i32 => Some(Self::DisplayUrl),
            x if x == Self::Mrl as i32 => Some(Self::Mrl),
            _ => None,
        }
    }

    /// Returns the raw Qt role identifier.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Folder management operations (`MLFoldersBaseModel::Operation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Operation {
    Add,
    Remove,
    Ban,
    Unban,
}

/// Minimal representation of upstream `vlc_ml_folder_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    pub mrl: String,
    pub banned: bool,
}

impl VlcMlFolder {
    pub fn new(mrl: impl Into<String>, banned: bool) -> Self {
        Self {
            mrl: mrl.into(),
            banned,
        }
    }
}

/// Entry-point event variants mirrored from `vlc_ml_event_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlEvent {
    EntryPointAdded { entry_point: String, success: bool },
    EntryPointRemoved { entry_point: String, success: bool },
    EntryPointBanned { entry_point: String, success: bool },
    EntryPointUnbanned { entry_point: String, success: bool },
    Other,
}

impl VlcMlEvent {
    /// Returns `true` if the event relates to an entry-point lifecycle change.
    pub const fn is_entry_point_event(&self) -> bool {
        matches!(
            self,
            Self::EntryPointAdded { .. }
                | Self::EntryPointRemoved { .. }
                | Self::EntryPointBanned { .. }
                | Self::EntryPointUnbanned { .. }
        )
    }
}

/// Lightweight handle representing `MainCtx*` passed to `MLFoldersBaseModel::setCtx`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MainCtx {
    pub id: u64,
    pub has_media_library: bool,
}

impl MainCtx {
    pub const fn new(id: u64, has_media_library: bool) -> Self {
        Self {
            id,
            has_media_library,
        }
    }
}

/// Signals emitted by `MLFoldersBaseModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum FoldersSignal {
    CtxChanged,
    OperationFailed { op: Operation, url: String },
    MLEntryPointModified,
}

/// Folder entry stored inside `MLFoldersBaseModel` (`MLFoldersBaseModel::EntryPoint`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EntryPoint {
    pub mrl: String,
    pub banned: bool,
}

impl EntryPoint {
    /// Constructs an [`EntryPoint`] from a `VlcMlFolder` (`EntryPoint(const vlc_ml_folder_t&)`).
    pub fn from_folder(entry_point: &VlcMlFolder) -> Self {
        Self {
            mrl: entry_point.mrl.clone(),
            banned: entry_point.banned,
        }
    }
}

impl From<&VlcMlFolder> for EntryPoint {
    fn from(entry_point: &VlcMlFolder) -> Self {
        Self::from_folder(entry_point)
    }
}

/// Backend interface abstracting `MediaLib` / `vlc_medialibrary_t` folder operations.
pub trait MediaLibraryBackend {
    fn list_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>>;
    fn list_banned_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>>;
    fn add_folder(&mut self, mrl: &str) -> VlcResult<()>;
    fn remove_folder(&mut self, mrl: &str) -> VlcResult<()>;
    fn ban_folder(&mut self, mrl: &str) -> VlcResult<()>;
    fn unban_folder(&mut self, mrl: &str) -> VlcResult<()>;
    fn reload_folder(&mut self, mrl: &str) -> VlcResult<()>;
}

/// Subclass contract mirroring `MLFoldersBaseModel`'s pure virtual methods.
pub trait MLFoldersBehavior {
    /// Requests removal of `mrl` from this model's backing collection.
    fn remove<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()>;

    /// Requests addition of `mrl` to this model's backing collection.
    fn add<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()>;

    /// Refreshes the list of folders from `backend`.
    fn list_folders<B: MediaLibraryBackend>(&self, backend: &B) -> VlcResult<Vec<VlcMlFolder>>;

    /// Inspects a media-library event and returns `Some((op, url))` if the operation failed.
    fn failed(&self, event: &VlcMlEvent) -> Option<(Operation, String)>;
}

/// Base list model for VLC media library entry points (`MLFoldersBaseModel`).
#[derive(Debug, Clone, Default)]
pub struct MLFoldersBaseModel {
    mrls: Vec<EntryPoint>,
    ctx: Option<MainCtx>,
    update_pending: bool,
    signals: Vec<FoldersSignal>,
}

impl MLFoldersBaseModel {
    /// Creates an empty `MLFoldersBaseModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the active `MainCtx` (`setCtx`).
    pub fn set_ctx(&mut self, ctx: Option<MainCtx>) {
        self.ctx = ctx;
        self.signals.push(FoldersSignal::CtxChanged);
    }

    /// Returns the current `MainCtx` (`getCtx`).
    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.ctx.as_ref()
    }

    /// Returns the number of folder entry points (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.mrls.len()
    }

    /// Returns a slice of loaded entry points.
    pub fn entries(&self) -> &[EntryPoint] {
        &self.mrls
    }

    /// Returns `true` when an asynchronous update is currently pending.
    pub const fn is_update_pending(&self) -> bool {
        self.update_pending
    }

    /// Returns item data for `row` and `role` (`data`).
    pub fn data(&self, row: usize, role: i32) -> Option<VlcValue> {
        let entry = self.mrls.get(row)?;
        if role == Roles::Banned.as_raw() {
            Some(VlcValue::Bool(entry.banned))
        } else if role == Roles::Mrl.as_raw() {
            Some(VlcValue::String(entry.mrl.clone()))
        } else if role == QT_DISPLAY_ROLE || role == Roles::DisplayUrl.as_raw() {
            url_to_display_string(&entry.mrl).map(VlcValue::String)
        } else {
            None
        }
    }

    /// Returns the QML role name mapping (`roleNames`).
    pub fn role_names() -> HashMap<i32, &'static str> {
        let mut roles = HashMap::with_capacity(3);
        roles.insert(Roles::DisplayUrl.as_raw(), "display_url");
        roles.insert(Roles::Banned.as_raw(), "banned");
        roles.insert(Roles::Mrl.as_raw(), "url");
        roles
    }

    /// Triggers a reload of the folder at `row` (`reload`).
    pub fn reload<B: MediaLibraryBackend>(&self, backend: &mut B, row: usize) -> VlcResult<()> {
        let entry = self
            .mrls
            .get(row)
            .ok_or_else(|| VlcError::InvalidArg(format!("folder row {row} out of bounds")))?;
        backend.reload_folder(&entry.mrl)
    }

    /// Removes the entry at `index` using `behavior` (`removeAt`).
    pub fn remove_at<B: MediaLibraryBackend, S: MLFoldersBehavior>(
        &self,
        backend: &mut B,
        behavior: &S,
        index: usize,
    ) -> VlcResult<()> {
        let entry = self
            .mrls
            .get(index)
            .ok_or_else(|| VlcError::InvalidArg(format!("folder index {index} out of bounds")))?;
        behavior.remove(backend, &entry.mrl)
    }

    /// Processes a media-library event (`onMlEvent`) using the subclass `failed` predicate.
    pub fn on_ml_event<S: MLFoldersBehavior>(&mut self, behavior: &S, event: &VlcMlEvent) {
        if !event.is_entry_point_event() {
            return;
        }
        if let Some((op, url)) = behavior.failed(event) {
            self.signals.push(FoldersSignal::OperationFailed { op, url });
        } else {
            self.signals.push(FoldersSignal::MLEntryPointModified);
        }
    }

    /// Applies an entry-point list refresh (`updateImpl`), guarding against re-entrant updates.
    pub fn update_impl<B: MediaLibraryBackend, S: MLFoldersBehavior>(
        &mut self,
        backend: &B,
        behavior: &S,
    ) -> VlcResult<()> {
        if self.update_pending {
            return Ok(());
        }
        self.update_pending = true;
        let result = behavior.list_folders(backend);
        match result {
            Ok(folders) => {
                self.mrls = folders.iter().map(EntryPoint::from_folder).collect();
                self.update_pending = false;
                Ok(())
            }
            Err(err) => {
                self.update_pending = false;
                Err(err)
            }
        }
    }

    /// Drains and returns all queued signals emitted since the last call.
    pub fn take_signals(&mut self) -> Vec<FoldersSignal> {
        std::mem::take(&mut self.signals)
    }
}

/// Strategy marker for active (non-banned) media-library folders (`MLFoldersModel`).
#[derive(Debug, Copy, Clone, Default)]
pub struct ActiveFoldersBehavior;

impl MLFoldersBehavior for ActiveFoldersBehavior {
    fn remove<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        backend.remove_folder(mrl)
    }

    fn add<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        backend.add_folder(mrl)
    }

    fn list_folders<B: MediaLibraryBackend>(&self, backend: &B) -> VlcResult<Vec<VlcMlFolder>> {
        backend.list_entry_points()
    }

    fn failed(&self, event: &VlcMlEvent) -> Option<(Operation, String)> {
        match event {
            VlcMlEvent::EntryPointAdded {
                entry_point,
                success: false,
            } => Some((Operation::Add, entry_point.clone())),
            VlcMlEvent::EntryPointRemoved {
                entry_point,
                success: false,
            } => Some((Operation::Remove, entry_point.clone())),
            _ => None,
        }
    }
}

/// Strategy marker for banned media-library folders (`MLBannedFoldersModel`).
#[derive(Debug, Copy, Clone, Default)]
pub struct BannedFoldersBehavior;

impl MLFoldersBehavior for BannedFoldersBehavior {
    fn remove<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        backend.unban_folder(mrl)
    }

    fn add<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        backend.ban_folder(mrl)
    }

    fn list_folders<B: MediaLibraryBackend>(&self, backend: &B) -> VlcResult<Vec<VlcMlFolder>> {
        backend.list_banned_entry_points()
    }

    fn failed(&self, event: &VlcMlEvent) -> Option<(Operation, String)> {
        match event {
            VlcMlEvent::EntryPointBanned {
                entry_point,
                success: false,
            } => Some((Operation::Ban, entry_point.clone())),
            VlcMlEvent::EntryPointUnbanned {
                entry_point,
                success: false,
            } => Some((Operation::Unban, entry_point.clone())),
            _ => None,
        }
    }
}

/// Concrete model for monitored media-library folders (`MLFoldersModel`).
#[derive(Debug, Clone, Default)]
pub struct MLFoldersModel {
    base: MLFoldersBaseModel,
}

impl MLFoldersModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn base(&self) -> &MLFoldersBaseModel {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut MLFoldersBaseModel {
        &mut self.base
    }

    pub fn set_ctx(&mut self, ctx: Option<MainCtx>, backend: Option<&dyn MediaLibraryBackend>) -> VlcResult<()> {
        self.base.set_ctx(ctx);
        if let Some(ml) = backend {
            self.update(ml)?;
        }
        Ok(())
    }

    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.base.get_ctx()
    }

    pub fn row_count(&self) -> usize {
        self.base.row_count()
    }

    pub fn data(&self, row: usize, role: i32) -> Option<VlcValue> {
        self.base.data(row, role)
    }

    pub fn role_names() -> HashMap<i32, &'static str> {
        MLFoldersBaseModel::role_names()
    }

    pub fn remove<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        ActiveFoldersBehavior.remove(backend, mrl)
    }

    pub fn add<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        ActiveFoldersBehavior.add(backend, mrl)
    }

    pub fn reload<B: MediaLibraryBackend>(&self, backend: &mut B, row: usize) -> VlcResult<()> {
        self.base.reload(backend, row)
    }

    pub fn remove_at<B: MediaLibraryBackend>(&self, backend: &mut B, index: usize) -> VlcResult<()> {
        self.base.remove_at(backend, &ActiveFoldersBehavior, index)
    }

    pub fn update(&mut self, backend: &dyn MediaLibraryBackend) -> VlcResult<()> {
        self.base.update_impl(&DynBackend(backend), &ActiveFoldersBehavior)
    }

    pub fn failed(&self, event: &VlcMlEvent) -> Option<(Operation, String)> {
        ActiveFoldersBehavior.failed(event)
    }

    pub fn on_ml_event(&mut self, event: &VlcMlEvent) {
        self.base.on_ml_event(&ActiveFoldersBehavior, event);
    }

    pub fn take_signals(&mut self) -> Vec<FoldersSignal> {
        self.base.take_signals()
    }
}

/// Concrete model for banned media-library folders (`MLBannedFoldersModel`).
#[derive(Debug, Clone, Default)]
pub struct MLBannedFoldersModel {
    base: MLFoldersBaseModel,
}

impl MLBannedFoldersModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn base(&self) -> &MLFoldersBaseModel {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut MLFoldersBaseModel {
        &mut self.base
    }

    pub fn set_ctx(&mut self, ctx: Option<MainCtx>, backend: Option<&dyn MediaLibraryBackend>) -> VlcResult<()> {
        self.base.set_ctx(ctx);
        if let Some(ml) = backend {
            self.update(ml)?;
        }
        Ok(())
    }

    pub fn get_ctx(&self) -> Option<&MainCtx> {
        self.base.get_ctx()
    }

    pub fn row_count(&self) -> usize {
        self.base.row_count()
    }

    pub fn data(&self, row: usize, role: i32) -> Option<VlcValue> {
        self.base.data(row, role)
    }

    pub fn role_names() -> HashMap<i32, &'static str> {
        MLFoldersBaseModel::role_names()
    }

    pub fn remove<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        BannedFoldersBehavior.remove(backend, mrl)
    }

    pub fn add<B: MediaLibraryBackend>(&self, backend: &mut B, mrl: &str) -> VlcResult<()> {
        BannedFoldersBehavior.add(backend, mrl)
    }

    pub fn reload<B: MediaLibraryBackend>(&self, backend: &mut B, row: usize) -> VlcResult<()> {
        self.base.reload(backend, row)
    }

    pub fn remove_at<B: MediaLibraryBackend>(&self, backend: &mut B, index: usize) -> VlcResult<()> {
        self.base.remove_at(backend, &BannedFoldersBehavior, index)
    }

    pub fn update(&mut self, backend: &dyn MediaLibraryBackend) -> VlcResult<()> {
        self.base.update_impl(&DynBackend(backend), &BannedFoldersBehavior)
    }

    pub fn failed(&self, event: &VlcMlEvent) -> Option<(Operation, String)> {
        BannedFoldersBehavior.failed(event)
    }

    pub fn on_ml_event(&mut self, event: &VlcMlEvent) {
        self.base.on_ml_event(&BannedFoldersBehavior, event);
    }

    pub fn take_signals(&mut self) -> Vec<FoldersSignal> {
        self.base.take_signals()
    }
}

struct DynBackend<'a>(&'a dyn MediaLibraryBackend);

impl MediaLibraryBackend for DynBackend<'_> {
    fn list_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>> {
        self.0.list_entry_points()
    }

    fn list_banned_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>> {
        self.0.list_banned_entry_points()
    }

    fn add_folder(&mut self, _mrl: &str) -> VlcResult<()> {
        Err(VlcError::Unsupported("read-only backend wrapper".into()))
    }

    fn remove_folder(&mut self, _mrl: &str) -> VlcResult<()> {
        Err(VlcError::Unsupported("read-only backend wrapper".into()))
    }

    fn ban_folder(&mut self, _mrl: &str) -> VlcResult<()> {
        Err(VlcError::Unsupported("read-only backend wrapper".into()))
    }

    fn unban_folder(&mut self, _mrl: &str) -> VlcResult<()> {
        Err(VlcError::Unsupported("read-only backend wrapper".into()))
    }

    fn reload_folder(&mut self, _mrl: &str) -> VlcResult<()> {
        Err(VlcError::Unsupported("read-only backend wrapper".into()))
    }
}

/// Converts a folder MRL/URL into a user-friendly display string (`urlToDisplayString`).
pub fn url_to_display_string(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = if let Some(rest) = trimmed.strip_prefix("file:///") {
        // Preserve leading '/' on Unix paths while keeping Windows drive paths like `C:/...`.
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' {
            rest
        } else {
            &trimmed["file://".len()..]
        }
    } else {
        trimmed
    };
    Some(percent_decode_lossy(stripped))
}

fn percent_decode_lossy(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockMediaLib {
        entry_points: Vec<VlcMlFolder>,
        banned_points: Vec<VlcMlFolder>,
        actions: Vec<String>,
    }

    impl MediaLibraryBackend for MockMediaLib {
        fn list_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>> {
            Ok(self.entry_points.clone())
        }

        fn list_banned_entry_points(&self) -> VlcResult<Vec<VlcMlFolder>> {
            Ok(self.banned_points.clone())
        }

        fn add_folder(&mut self, mrl: &str) -> VlcResult<()> {
            self.actions.push(format!("add:{mrl}"));
            Ok(())
        }

        fn remove_folder(&mut self, mrl: &str) -> VlcResult<()> {
            self.actions.push(format!("remove:{mrl}"));
            Ok(())
        }

        fn ban_folder(&mut self, mrl: &str) -> VlcResult<()> {
            self.actions.push(format!("ban:{mrl}"));
            Ok(())
        }

        fn unban_folder(&mut self, mrl: &str) -> VlcResult<()> {
            self.actions.push(format!("unban:{mrl}"));
            Ok(())
        }

        fn reload_folder(&mut self, mrl: &str) -> VlcResult<()> {
            self.actions.push(format!("reload:{mrl}"));
            Ok(())
        }
    }

    #[test]
    fn roles_and_role_names_match_upstream_values() {
        assert_eq!(Roles::Banned.as_raw(), QT_USER_ROLE + 1);
        assert_eq!(Roles::DisplayUrl.as_raw(), QT_USER_ROLE + 2);
        assert_eq!(Roles::Mrl.as_raw(), QT_USER_ROLE + 3);
        assert_eq!(Roles::from_raw(Roles::Mrl.as_raw()), Some(Roles::Mrl));
        assert_eq!(Roles::from_raw(9999), None);

        let names = MLFoldersBaseModel::role_names();
        assert_eq!(names.get(&Roles::DisplayUrl.as_raw()), Some(&"display_url"));
        assert_eq!(names.get(&Roles::Banned.as_raw()), Some(&"banned"));
        assert_eq!(names.get(&Roles::Mrl.as_raw()), Some(&"url"));
    }

    #[test]
    fn folders_model_populates_data_and_dispatches_actions() {
        let mut backend = MockMediaLib {
            entry_points: vec![
                VlcMlFolder::new("file:///home/user/My%20Music", false),
                VlcMlFolder::new("file:///C:/Videos", false),
            ],
            ..Default::default()
        };

        let mut model = MLFoldersModel::new();
        model
            .set_ctx(Some(MainCtx::new(1, true)), Some(&backend))
            .expect("update should succeed");

        assert_eq!(model.row_count(), 2);
        assert_eq!(
            model.data(0, Roles::Banned.as_raw()),
            Some(VlcValue::Bool(false))
        );
        assert_eq!(
            model.data(0, Roles::Mrl.as_raw()),
            Some(VlcValue::String("file:///home/user/My%20Music".to_string()))
        );
        assert_eq!(
            model.data(0, QT_DISPLAY_ROLE),
            Some(VlcValue::String("/home/user/My Music".to_string()))
        );
        assert_eq!(
            model.data(1, Roles::DisplayUrl.as_raw()),
            Some(VlcValue::String("C:/Videos".to_string()))
        );
        assert_eq!(model.data(5, Roles::Mrl.as_raw()), None);

        model.add(&mut backend, "file:///tmp/media").unwrap();
        model.reload(&mut backend, 0).unwrap();
        model.remove_at(&mut backend, 1).unwrap();
        assert_eq!(
            backend.actions,
            vec![
                "add:file:///tmp/media",
                "reload:file:///home/user/My%20Music",
                "remove:file:///C:/Videos",
            ]
        );
    }

    #[test]
    fn banned_model_maps_add_remove_to_ban_unban_and_handles_events() {
        let mut backend = MockMediaLib {
            banned_points: vec![VlcMlFolder::new("file:///mnt/ignored", true)],
            ..Default::default()
        };

        let mut banned = MLBannedFoldersModel::new();
        banned.update(&backend).unwrap();
        assert_eq!(banned.row_count(), 1);
        assert_eq!(
            banned.data(0, Roles::Banned.as_raw()),
            Some(VlcValue::Bool(true))
        );

        banned.add(&mut backend, "file:///mnt/newban").unwrap();
        banned.remove_at(&mut backend, 0).unwrap();
        assert_eq!(
            backend.actions,
            vec!["ban:file:///mnt/newban", "unban:file:///mnt/ignored"]
        );

        banned.on_ml_event(&VlcMlEvent::EntryPointBanned {
            entry_point: "file:///mnt/fail".to_string(),
            success: false,
        });
        banned.on_ml_event(&VlcMlEvent::EntryPointUnbanned {
            entry_point: "file:///mnt/ok".to_string(),
            success: true,
        });
        banned.on_ml_event(&VlcMlEvent::Other);

        let signals = banned.take_signals();
        assert_eq!(
            signals,
            vec![
                FoldersSignal::OperationFailed {
                    op: Operation::Ban,
                    url: "file:///mnt/fail".to_string(),
                },
                FoldersSignal::MLEntryPointModified,
            ]
        );
    }

    #[test]
    fn active_folders_model_event_failure_detection() {
        let mut model = MLFoldersModel::new();
        model.on_ml_event(&VlcMlEvent::EntryPointAdded {
            entry_point: "file:///bad".to_string(),
            success: false,
        });
        model.on_ml_event(&VlcMlEvent::EntryPointRemoved {
            entry_point: "file:///bad_rm".to_string(),
            success: false,
        });
        // Banned failures are ignored by MLFoldersModel (not MLBannedFoldersModel)
        model.on_ml_event(&VlcMlEvent::EntryPointBanned {
            entry_point: "file:///ignored".to_string(),
            success: false,
        });

        assert_eq!(
            model.take_signals(),
            vec![
                FoldersSignal::OperationFailed {
                    op: Operation::Add,
                    url: "file:///bad".to_string(),
                },
                FoldersSignal::OperationFailed {
                    op: Operation::Remove,
                    url: "file:///bad_rm".to_string(),
                },
                FoldersSignal::MLEntryPointModified,
            ]
        );
    }
}
