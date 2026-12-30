//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/video-library/VLCLibraryShowsDataSource.m`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::fmt;

use crate::prelude::*;

/// Notification name posted when the library model resets its list of shows
/// (`VLCLibraryModelListOfShowsReset`).
pub const VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET: &str = "VLCLibraryModelListOfShowsReset";

/// Notification name posted when a show is deleted from the library model
/// (`VLCLibraryModelShowDeleted`).
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";

/// Notification name posted when a show is updated in the library model
/// (`VLCLibraryModelShowUpdated`).
pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";

/// Parent grouping categories for macOS media library data sources
/// (`VLCMediaLibraryParentGroupType` in `VLCLibraryDataTypes.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
    AudioLibrary,
    RecentAudios,
    RecentVideos,
    VideoLibrary,
    RecentlyAddedVideos,
    RecentlyAddedAudios,
    FavoriteAudios,
    MostPlayedAudios,
    AllFavorites,
}

/// Representation of a TV/video show stored in the VLC media library
/// (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub summary: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
    pub last_updated: VlcTick,
    pub meta: VlcMeta,
}

impl VlcMediaLibraryShow {
    /// Creates a new show entry with the given library ID and display name.
    pub fn new(library_id: i64, name: impl Into<String>) -> Self {
        let name = name.into();
        let mut meta = VlcMeta::new();
        meta.set("title", name.clone());
        Self {
            library_id,
            name,
            summary: String::new(),
            tvdb_id: String::new(),
            release_year: 0,
            episode_count: 0,
            season_count: 0,
            last_updated: VLC_TICK_INVALID,
            meta,
        }
    }

    /// Builder helper setting summary, TVDB identifier, release year, and counts.
    pub fn with_details(
        mut self,
        summary: impl Into<String>,
        tvdb_id: impl Into<String>,
        release_year: u32,
        season_count: u32,
        episode_count: u32,
    ) -> Self {
        self.summary = summary.into();
        self.tvdb_id = tvdb_id.into();
        self.release_year = release_year;
        self.season_count = season_count;
        self.episode_count = episode_count;
        self
    }
}

/// Payload carried by a model notification dispatched to [`VlcLibraryShowsDataSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VlcLibraryShowNotificationPayload {
    /// Empty notification payload (used by `VLCLibraryModelListOfShowsReset`).
    None,
    /// Show object payload (used by `VLCLibraryModelShowUpdated`).
    Show(VlcMediaLibraryShow),
    /// Numeric library ID payload (used by `VLCLibraryModelShowDeleted`).
    ShowId(i64),
}

/// Snapshot diff result computed by
/// [`VlcLibraryShowsDataSource::apply_snapshot_for_changed_item_id`], mirroring
/// `VLCLibraryAbstractGroupingDataSource`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SnapshotUpdateAction {
    /// No snapshot change occurred yet.
    None,
    /// Full view/snapshot reload was required.
    FullReload,
    /// Single show at `index` was deleted incrementally.
    DeleteItemAt(usize),
    /// Single show at `index` was updated in place incrementally.
    ReloadItemAt(usize),
}

/// Backing model interface supplying the current list of shows
/// (`VLCLibraryModel.listOfShows`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryShowsModel {
    shows: Vec<VlcMediaLibraryShow>,
}

impl VlcLibraryShowsModel {
    /// Creates an empty show model.
    pub fn new() -> Self {
        Self { shows: Vec::new() }
    }

    /// Creates a show model pre-populated with the supplied shows.
    pub fn with_shows(shows: Vec<VlcMediaLibraryShow>) -> Self {
        Self { shows }
    }

    /// Returns the model's current list of shows (`listOfShows`).
    pub fn list_of_shows(&self) -> &[VlcMediaLibraryShow] {
        &self.shows
    }

    /// Replaces the model's list of shows.
    pub fn set_shows(&mut self, shows: Vec<VlcMediaLibraryShow>) {
        self.shows = shows;
    }

    /// Inserts or updates a show in the model by `library_id`.
    pub fn upsert_show(&mut self, show: VlcMediaLibraryShow) {
        if let Some(existing) = self
            .shows
            .iter_mut()
            .find(|item| item.library_id == show.library_id)
        {
            *existing = show;
        } else {
            self.shows.push(show);
        }
    }

    /// Removes a show with `library_id` from the model, returning `true` if found.
    pub fn delete_show(&mut self, library_id: i64) -> bool {
        let prev_len = self.shows.len();
        self.shows.retain(|item| item.library_id != library_id);
        self.shows.len() != prev_len
    }
}

/// Data source connecting `VLCLibraryModel` show collections and notifications to
/// the macOS library video-shows views (`VLCLibraryShowsDataSource`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryShowsDataSource {
    model: VlcLibraryShowsModel,
    backing_array_snapshot: Vec<VlcMediaLibraryShow>,
    observed_notifications: Vec<&'static str>,
    connected: bool,
    reload_count: u64,
    last_update_action: SnapshotUpdateAction,
}

impl Default for VlcLibraryShowsDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for VlcLibraryShowsDataSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcLibraryShowsDataSource(connected={}, shows={}, reloads={})",
            self.connected,
            self.backing_array_snapshot.len(),
            self.reload_count
        )
    }
}

impl VlcLibraryShowsDataSource {
    /// Initializes the data source and immediately connects to notification
    /// subscriptions (`init` -> `[self connect]`).
    pub fn new() -> Self {
        Self::with_model(VlcLibraryShowsModel::new())
    }

    /// Initializes the data source backed by the given `VlcLibraryShowsModel`
    /// and connects immediately.
    pub fn with_model(model: VlcLibraryShowsModel) -> Self {
        let mut ds = Self {
            model,
            backing_array_snapshot: Vec::new(),
            observed_notifications: Vec::new(),
            connected: false,
            reload_count: 0,
            last_update_action: SnapshotUpdateAction::None,
        };
        ds.connect();
        ds
    }

    /// Registers observers for `VLCLibraryModelListOfShowsReset`,
    /// `VLCLibraryModelShowDeleted`, and `VLCLibraryModelShowUpdated`, then
    /// reloads data (`connect`).
    pub fn connect(&mut self) {
        self.observed_notifications.clear();
        self.observed_notifications
            .push(VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET);
        self.observed_notifications
            .push(VLC_LIBRARY_MODEL_SHOW_DELETED);
        self.observed_notifications
            .push(VLC_LIBRARY_MODEL_SHOW_UPDATED);
        self.connected = true;
        self.reload_data();
    }

    /// Removes all registered notification observers (`disconnect`).
    pub fn disconnect(&mut self) {
        self.observed_notifications.clear();
        self.connected = false;
    }

    /// Returns whether the data source is currently connected to notifications.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the list of currently observed notification names.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Returns a mutable reference to the underlying show model.
    pub fn library_model_mut(&mut self) -> &mut VlcLibraryShowsModel {
        &mut self.model
    }

    /// Returns a shared reference to the underlying show model.
    pub fn library_model(&self) -> &VlcLibraryShowsModel {
        &self.model
    }

    /// Replaces the underlying model and reloads the snapshot
    /// (`setLibraryModel:`).
    pub fn set_library_model(&mut self, model: VlcLibraryShowsModel) {
        if self.model == model {
            return;
        }
        self.model = model;
        self.reload_data();
    }

    /// Returns the model's current backing array (`sourceBackingArray` ->
    /// `self.libraryModel.listOfShows`).
    pub fn source_backing_array(&self) -> &[VlcMediaLibraryShow] {
        self.model.list_of_shows()
    }

    /// Returns the cached snapshot backing array exposed to views (`backingArray`).
    pub fn backing_array(&self) -> &[VlcMediaLibraryShow] {
        &self.backing_array_snapshot
    }

    /// Returns the parent group type managed by this data source
    /// (`currentParentType` -> `VLCMediaLibraryParentGroupTypeShow`).
    pub fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Show
    }

    /// Reloads the cached snapshot from `source_backing_array` (`reloadData`).
    pub fn reload_data(&mut self) {
        self.backing_array_snapshot = self.source_backing_array().to_vec();
        self.reload_count = self.reload_count.saturating_add(1);
        self.last_update_action = SnapshotUpdateAction::FullReload;
    }

    /// Returns the total number of full reloads performed.
    pub fn reload_count(&self) -> u64 {
        self.reload_count
    }

    /// Returns the action produced by the most recent snapshot update.
    pub fn last_update_action(&self) -> SnapshotUpdateAction {
        self.last_update_action
    }

    /// Finds the index of a show in the current backing snapshot by `library_id`.
    pub fn index_of_show(&self, library_id: i64) -> Option<usize> {
        self.backing_array_snapshot
            .iter()
            .position(|show| show.library_id == library_id)
    }

    /// Handles `VLCLibraryModelListOfShowsReset` notifications
    /// (`libraryModelShowsListReset:`).
    pub fn library_model_shows_list_reset(&mut self) {
        self.reload_data();
    }

    /// Handles `VLCLibraryModelShowUpdated` notifications
    /// (`libraryModelShowUpdated:`).
    pub fn library_model_show_updated(&mut self, show: &VlcMediaLibraryShow) -> SnapshotUpdateAction {
        self.apply_snapshot_for_changed_item_id(show.library_id, false)
    }

    /// Handles `VLCLibraryModelShowDeleted` notifications
    /// (`libraryModelShowDeleted:`).
    pub fn library_model_show_deleted(&mut self, show_id: i64) -> SnapshotUpdateAction {
        self.apply_snapshot_for_changed_item_id(show_id, true)
    }

    /// Dispatches a named notification and payload to the corresponding handler
    /// if the data source is currently observing that notification.
    pub fn handle_notification(
        &mut self,
        name: &str,
        payload: VlcLibraryShowNotificationPayload,
    ) -> VlcResult<SnapshotUpdateAction> {
        if !self.connected || !self.observed_notifications.contains(&name) {
            return Ok(SnapshotUpdateAction::None);
        }

        match (name, payload) {
            (VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET, VlcLibraryShowNotificationPayload::None) => {
                self.library_model_shows_list_reset();
                Ok(self.last_update_action)
            }
            (VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET, _) => Err(VlcError::InvalidArg(
                "VLCLibraryModelListOfShowsReset expects empty payload".to_string(),
            )),
            (VLC_LIBRARY_MODEL_SHOW_UPDATED, VlcLibraryShowNotificationPayload::Show(show)) => {
                Ok(self.library_model_show_updated(&show))
            }
            (VLC_LIBRARY_MODEL_SHOW_UPDATED, _) => Err(VlcError::InvalidArg(
                "VLCLibraryModelShowUpdated expects a Show payload".to_string(),
            )),
            (VLC_LIBRARY_MODEL_SHOW_DELETED, VlcLibraryShowNotificationPayload::ShowId(id)) => {
                Ok(self.library_model_show_deleted(id))
            }
            (VLC_LIBRARY_MODEL_SHOW_DELETED, _) => Err(VlcError::InvalidArg(
                "VLCLibraryModelShowDeleted expects a ShowId payload".to_string(),
            )),
            _ => Err(VlcError::Unsupported(format!(
                "unrecognized notification for VLCLibraryShowsDataSource: {name}"
            ))),
        }
    }

    /// Applies an incremental snapshot diff or falls back to a full reload when
    /// `library_id` changes (`applySnapshotForChangedItemID:isDeletion:`).
    pub fn apply_snapshot_for_changed_item_id(
        &mut self,
        library_id: i64,
        is_deletion: bool,
    ) -> SnapshotUpdateAction {
        let new_snapshot = self.source_backing_array().to_vec();
        let old_ids: Vec<i64> = self
            .backing_array_snapshot
            .iter()
            .map(|item| item.library_id)
            .collect();
        let new_ids: Vec<i64> = new_snapshot.iter().map(|item| item.library_id).collect();

        let old_index = old_ids.iter().position(|&id| id == library_id);
        let new_index = new_ids.iter().position(|&id| id == library_id);

        if is_deletion {
            let can_delete = match (old_index, new_index) {
                (Some(old_idx), None) if old_ids.len() == new_ids.len() + 1 => old_ids
                    .iter()
                    .enumerate()
                    .filter(|&(idx, _)| idx != old_idx)
                    .map(|(_, &id)| id)
                    .eq(new_ids.iter().copied()),
                _ => false,
            };

            self.backing_array_snapshot = new_snapshot;
            let action = if can_delete {
                SnapshotUpdateAction::DeleteItemAt(old_index.unwrap_or(0))
            } else {
                self.reload_count = self.reload_count.saturating_add(1);
                SnapshotUpdateAction::FullReload
            };
            self.last_update_action = action;
            return action;
        }

        let can_reload_item = matches!(
            (old_index, new_index),
            (Some(old_idx), Some(new_idx)) if old_idx == new_idx && old_ids == new_ids
        );

        self.backing_array_snapshot = new_snapshot;
        let action = if can_reload_item {
            SnapshotUpdateAction::ReloadItemAt(new_index.unwrap_or(0))
        } else {
            self.reload_count = self.reload_count.saturating_add(1);
            SnapshotUpdateAction::FullReload
        };
        self.last_update_action = action;
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_connects_observes_expected_notifications_and_sets_parent_type() {
        let mut model = VlcLibraryShowsModel::new();
        model.upsert_show(VlcMediaLibraryShow::new(101, "Planet Earth"));

        let mut ds = VlcLibraryShowsDataSource::with_model(model);
        assert!(ds.is_connected());
        assert_eq!(
            ds.observed_notifications(),
            &[
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VLC_LIBRARY_MODEL_SHOW_DELETED,
                VLC_LIBRARY_MODEL_SHOW_UPDATED,
            ]
        );
        assert_eq!(
            ds.current_parent_type(),
            VlcMediaLibraryParentGroupType::Show
        );
        assert_eq!(ds.backing_array().len(), 1);
        assert_eq!(ds.backing_array()[0].name, "Planet Earth");

        ds.disconnect();
        assert!(!ds.is_connected());
        assert!(ds.observed_notifications().is_empty());
    }

    #[test]
    fn incremental_update_and_deletion_follow_snapshot_diff_rules() {
        let shows = vec![
            VlcMediaLibraryShow::new(1, "Show A"),
            VlcMediaLibraryShow::new(2, "Show B"),
            VlcMediaLibraryShow::new(3, "Show C"),
        ];
        let mut ds = VlcLibraryShowsDataSource::with_model(VlcLibraryShowsModel::with_shows(shows));

        let updated_b = VlcMediaLibraryShow::new(2, "Show B (Remastered)")
            .with_details("Updated summary", "tvdb-2", 2024, 2, 16);
        ds.library_model_mut().upsert_show(updated_b.clone());

        let update_action = ds
            .handle_notification(
                VLC_LIBRARY_MODEL_SHOW_UPDATED,
                VlcLibraryShowNotificationPayload::Show(updated_b),
            )
            .expect("show update notification should succeed");
        assert_eq!(update_action, SnapshotUpdateAction::ReloadItemAt(1));
        assert_eq!(ds.backing_array()[1].name, "Show B (Remastered)");
        assert_eq!(ds.backing_array()[1].episode_count, 16);

        assert!(ds.library_model_mut().delete_show(2));
        let delete_action = ds
            .handle_notification(
                VLC_LIBRARY_MODEL_SHOW_DELETED,
                VlcLibraryShowNotificationPayload::ShowId(2),
            )
            .expect("show delete notification should succeed");
        assert_eq!(delete_action, SnapshotUpdateAction::DeleteItemAt(1));
        assert_eq!(ds.backing_array().len(), 2);
        assert_eq!(ds.index_of_show(2), None);
        assert_eq!(ds.index_of_show(3), Some(1));
    }

    #[test]
    fn list_reset_and_disconnected_notifications_behave_faithfully() {
        let mut ds = VlcLibraryShowsDataSource::new();
        let initial_reloads = ds.reload_count();

        ds.library_model_mut()
            .set_shows(vec![VlcMediaLibraryShow::new(42, "Cosmos")]);
        let action = ds
            .handle_notification(
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VlcLibraryShowNotificationPayload::None,
            )
            .expect("list reset notification should succeed");
        assert_eq!(action, SnapshotUpdateAction::FullReload);
        assert_eq!(ds.reload_count(), initial_reloads + 1);
        assert_eq!(ds.backing_array().len(), 1);
        assert_eq!(ds.backing_array()[0].library_id, 42);

        // Mismatched payload returns VlcError::InvalidArg when connected.
        let err = ds
            .handle_notification(
                VLC_LIBRARY_MODEL_SHOW_DELETED,
                VlcLibraryShowNotificationPayload::None,
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Disconnected data source ignores notifications cleanly.
        ds.disconnect();
        let noop = ds
            .handle_notification(
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VlcLibraryShowNotificationPayload::None,
            )
            .expect("disconnected notification should be ignored");
        assert_eq!(noop, SnapshotUpdateAction::None);
    }
}
