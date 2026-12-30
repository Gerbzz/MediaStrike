//! Pure-Rust port of `modules/gui/macosx/library/video-library/VLCLibraryShowsDataSource.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/video-library/VLCLibraryShowsDataSource.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! Declares [`VlcLibraryShowsDataSource`], the pure-Rust representation of the
//! Objective-C interface:
//! `@interface VLCLibraryShowsDataSource : VLCLibraryAbstractGroupingDataSource <VLCLibraryConnectableDataSource>`.

use std::fmt;

use crate::prelude::*;

/// Upstream notification name for full reset of the shows list (`VLCLibraryModelListOfShowsReset`).
pub const VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET: &str = "VLCLibraryModelListOfShowsReset";

/// Upstream notification name for show deletion (`VLCLibraryModelShowDeleted`).
pub const VLC_LIBRARY_MODEL_SHOW_DELETED: &str = "VLCLibraryModelShowDeleted";

/// Upstream notification name for show update (`VLCLibraryModelShowUpdated`).
pub const VLC_LIBRARY_MODEL_SHOW_UPDATED: &str = "VLCLibraryModelShowUpdated";

/// Parent group category for a library view (`VLCMediaLibraryParentGroupType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown,
    AudioRoot,
    VideoRoot,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Show,
    Folder,
}

/// Base library data source marker trait (`@protocol VLCLibraryDataSource <NSObject>`).
pub trait VlcLibraryDataSource {}

/// Connectable data source contract (`@protocol VLCLibraryConnectableDataSource <VLCLibraryDataSource>`).
pub trait VlcLibraryConnectableDataSource: VlcLibraryDataSource {
    /// Connects observers/listeners to the underlying library model and performs an initial reload.
    fn connect(&mut self);

    /// Disconnects observers/listeners from the underlying library model.
    fn disconnect(&mut self);
}

/// Grouping data source contract inherited from `VLCLibraryAbstractGroupingDataSource`.
pub trait VlcLibraryGroupingDataSource: VlcLibraryDataSource {
    /// Returns the parent group type represented by this data source.
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType;

    /// Reloads the backing array from the source model.
    fn reload_data(&mut self);

    /// Applies an incremental snapshot update or deletion for `library_id`.
    fn apply_snapshot_for_changed_item_id(
        &mut self,
        library_id: i64,
        is_deletion: bool,
    ) -> VlcResult<ShowsSnapshotEvent>;
}

/// Notification channels observed by [`VlcLibraryShowsDataSource`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShowsNotificationKind {
    ListOfShowsReset,
    ShowDeleted,
    ShowUpdated,
}

impl ShowsNotificationKind {
    /// Returns the upstream `NSNotification` name constant.
    pub const fn notification_name(self) -> &'static str {
        match self {
            Self::ListOfShowsReset => VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
            Self::ShowDeleted => VLC_LIBRARY_MODEL_SHOW_DELETED,
            Self::ShowUpdated => VLC_LIBRARY_MODEL_SHOW_UPDATED,
        }
    }
}

/// Pure-Rust representation of a TV show entry (`VLCMediaLibraryShow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub name: String,
    pub short_summary: String,
    pub artwork_mrl: Option<String>,
    pub episode_count: usize,
    pub season_count: usize,
    pub duration: VlcTick,
    pub metadata: VlcMeta,
}

impl VlcMediaLibraryShow {
    /// Creates a new show record with valid default tick and empty metadata.
    pub fn new(
        library_id: i64,
        name: impl Into<String>,
        episode_count: usize,
        season_count: usize,
    ) -> Self {
        Self {
            library_id,
            name: name.into(),
            short_summary: String::new(),
            artwork_mrl: None,
            episode_count,
            season_count,
            duration: VLC_TICK_INVALID,
            metadata: VlcMeta::new(),
        }
    }

    /// Attaches total show duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Attaches a short summary description.
    pub fn with_short_summary(mut self, summary: impl Into<String>) -> Self {
        self.short_summary = summary.into();
        self
    }

    /// Attaches an artwork MRL.
    pub fn with_artwork_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.artwork_mrl = Some(mrl.into());
        self
    }

    /// Returns a [`VlcValue`] representation of the show's library identifier.
    pub const fn library_id_value(&self) -> VlcValue {
        VlcValue::Int(self.library_id)
    }
}

/// Outcome recorded when reloading or applying an incremental show snapshot.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ShowsSnapshotEvent {
    FullReload {
        item_count: usize,
    },
    Updated {
        library_id: i64,
        index: usize,
    },
    Inserted {
        library_id: i64,
        index: usize,
    },
    Deleted {
        library_id: i64,
        previous_index: usize,
    },
}

/// Pure-Rust interface corresponding to `VLCLibraryShowsDataSource`
/// (`VLCLibraryAbstractGroupingDataSource <VLCLibraryConnectableDataSource>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryShowsDataSource {
    connected: bool,
    observed_notifications: Vec<&'static str>,
    source_shows: Vec<VlcMediaLibraryShow>,
    backing_array: Vec<VlcMediaLibraryShow>,
    selected_index: Option<usize>,
    reload_count: u64,
    last_sync_tick: VlcTick,
    snapshot_history: Vec<ShowsSnapshotEvent>,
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
            self.backing_array.len(),
            self.reload_count
        )
    }
}

impl VlcLibraryShowsDataSource {
    /// Initializes a new shows data source and connects observers, matching
    /// `-[VLCLibraryShowsDataSource init]`.
    pub fn new() -> Self {
        let mut instance = Self::disconnected();
        instance.connect();
        instance
    }

    /// Creates a shows data source in the disconnected state without observers attached.
    pub fn disconnected() -> Self {
        Self {
            connected: false,
            observed_notifications: Vec::new(),
            source_shows: Vec::new(),
            backing_array: Vec::new(),
            selected_index: None,
            reload_count: 0,
            last_sync_tick: VLC_TICK_INVALID,
            snapshot_history: Vec::new(),
        }
    }

    /// Returns `true` when observers are actively connected.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Returns the list of upstream notification names currently observed.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Replaces the underlying model show list (`VLCLibraryModel.listOfShows`).
    pub fn set_source_shows(&mut self, shows: Vec<VlcMediaLibraryShow>) {
        self.source_shows = shows;
    }

    /// Returns the current model source array (`sourceBackingArray`).
    pub fn source_backing_array(&self) -> &[VlcMediaLibraryShow] {
        &self.source_shows
    }

    /// Returns the active snapshot backing array exposed to views (`backingArray`).
    pub fn backing_array(&self) -> &[VlcMediaLibraryShow] {
        &self.backing_array
    }

    /// Returns the number of shows in the active backing array.
    pub fn show_count(&self) -> usize {
        self.backing_array.len()
    }

    /// Returns the show at `index`, or [`VlcError::InvalidArg`] if out of bounds.
    pub fn show_at(&self, index: usize) -> VlcResult<&VlcMediaLibraryShow> {
        self.backing_array.get(index).ok_or_else(|| {
            VlcError::InvalidArg(format!("show index {index} out of bounds"))
        })
    }

    /// Finds the index of a show by `library_id` in `backing_array`.
    pub fn find_show_index(&self, library_id: i64) -> Option<usize> {
        self.backing_array
            .iter()
            .position(|show| show.library_id == library_id)
    }

    /// Selects the show at `index`, validating bounds.
    pub fn select_show_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.backing_array.len() {
            return Err(VlcError::InvalidArg(format!(
                "cannot select show index {index}: len is {}",
                self.backing_array.len()
            )));
        }
        self.selected_index = Some(index);
        Ok(())
    }

    /// Returns the currently selected show index, if any.
    pub const fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns the currently selected show, if any.
    pub fn selected_show(&self) -> Option<&VlcMediaLibraryShow> {
        self.selected_index.and_then(|idx| self.backing_array.get(idx))
    }

    /// Returns the number of full reloads performed.
    pub const fn reload_count(&self) -> u64 {
        self.reload_count
    }

    /// Returns the [`VlcTick`] recorded for the latest handled notification.
    pub const fn last_sync_tick(&self) -> VlcTick {
        self.last_sync_tick
    }

    /// Returns the recorded snapshot events in chronological order.
    pub fn snapshot_history(&self) -> &[ShowsSnapshotEvent] {
        &self.snapshot_history
    }

    /// Dispatches a library model notification when connected.
    pub fn handle_notification(
        &mut self,
        kind: ShowsNotificationKind,
        updated_show: Option<VlcMediaLibraryShow>,
        deleted_library_id: Option<i64>,
        tick: VlcTick,
    ) -> VlcResult<ShowsSnapshotEvent> {
        if !self.connected {
            return Err(VlcError::Generic(
                "VLCLibraryShowsDataSource is disconnected".to_string(),
            ));
        }

        self.last_sync_tick = tick;
        match kind {
            ShowsNotificationKind::ListOfShowsReset => {
                self.reload_data();
                Ok(ShowsSnapshotEvent::FullReload {
                    item_count: self.backing_array.len(),
                })
            }
            ShowsNotificationKind::ShowUpdated => {
                let show = updated_show.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "ShowUpdated notification requires updated_show payload".to_string(),
                    )
                })?;
                let library_id = show.library_id;
                if let Some(pos) = self
                    .source_shows
                    .iter()
                    .position(|existing| existing.library_id == library_id)
                {
                    self.source_shows[pos] = show;
                } else {
                    self.source_shows.push(show);
                }
                self.apply_snapshot_for_changed_item_id(library_id, false)
            }
            ShowsNotificationKind::ShowDeleted => {
                let library_id = deleted_library_id.ok_or_else(|| {
                    VlcError::InvalidArg(
                        "ShowDeleted notification requires deleted_library_id".to_string(),
                    )
                })?;
                self.source_shows
                    .retain(|existing| existing.library_id != library_id);
                self.apply_snapshot_for_changed_item_id(library_id, true)
            }
        }
    }

    fn preserve_selection_by_id(&mut self, previous_selected_id: Option<i64>) {
        self.selected_index = previous_selected_id.and_then(|id| self.find_show_index(id));
    }
}

impl VlcLibraryDataSource for VlcLibraryShowsDataSource {}

impl VlcLibraryConnectableDataSource for VlcLibraryShowsDataSource {
    fn connect(&mut self) {
        self.observed_notifications = vec![
            VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
            VLC_LIBRARY_MODEL_SHOW_DELETED,
            VLC_LIBRARY_MODEL_SHOW_UPDATED,
        ];
        self.connected = true;
        self.reload_data();
    }

    fn disconnect(&mut self) {
        self.observed_notifications.clear();
        self.connected = false;
    }
}

impl VlcLibraryGroupingDataSource for VlcLibraryShowsDataSource {
    fn current_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Show
    }

    fn reload_data(&mut self) {
        let selected_id = self.selected_show().map(|show| show.library_id);
        self.backing_array = self.source_shows.clone();
        self.preserve_selection_by_id(selected_id);
        self.reload_count = self.reload_count.saturating_add(1);
        self.snapshot_history.push(ShowsSnapshotEvent::FullReload {
            item_count: self.backing_array.len(),
        });
    }

    fn apply_snapshot_for_changed_item_id(
        &mut self,
        library_id: i64,
        is_deletion: bool,
    ) -> VlcResult<ShowsSnapshotEvent> {
        let selected_id = self.selected_show().map(|show| show.library_id);

        if is_deletion {
            let Some(pos) = self.find_show_index(library_id) else {
                return Err(VlcError::NotFound(format!(
                    "show with library_id {library_id} not found for deletion"
                )));
            };
            self.backing_array.remove(pos);
            self.preserve_selection_by_id(selected_id);
            let event = ShowsSnapshotEvent::Deleted {
                library_id,
                previous_index: pos,
            };
            self.snapshot_history.push(event);
            return Ok(event);
        }

        let updated = self
            .source_shows
            .iter()
            .find(|show| show.library_id == library_id)
            .cloned()
            .ok_or_else(|| {
                VlcError::NotFound(format!(
                    "show with library_id {library_id} not found in source model"
                ))
            })?;

        let event = if let Some(pos) = self.find_show_index(library_id) {
            self.backing_array[pos] = updated;
            ShowsSnapshotEvent::Updated {
                library_id,
                index: pos,
            }
        } else {
            let index = self.backing_array.len();
            self.backing_array.push(updated);
            ShowsSnapshotEvent::Inserted { library_id, index }
        };

        self.preserve_selection_by_id(selected_id);
        self.snapshot_history.push(event);
        Ok(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_connects_observers_and_sets_show_parent_type() {
        let mut ds = VlcLibraryShowsDataSource::new();
        assert!(ds.is_connected());
        assert_eq!(ds.current_parent_type(), VlcMediaLibraryParentGroupType::Show);
        assert_eq!(
            ds.observed_notifications(),
            &[
                VLC_LIBRARY_MODEL_LIST_OF_SHOWS_RESET,
                VLC_LIBRARY_MODEL_SHOW_DELETED,
                VLC_LIBRARY_MODEL_SHOW_UPDATED,
            ]
        );
        assert_eq!(ds.reload_count(), 1);
        assert_eq!(ds.show_count(), 0);

        ds.disconnect();
        assert!(!ds.is_connected());
        assert!(ds.observed_notifications().is_empty());
    }

    #[test]
    fn notification_lifecycle_updates_inserts_and_deletes_shows() {
        let mut ds = VlcLibraryShowsDataSource::new();
        let show1 = VlcMediaLibraryShow::new(101, "Cosmos", 13, 1)
            .with_duration(vlc_tick_from_sec(46_800))
            .with_short_summary("Science documentary");
        let show2 = VlcMediaLibraryShow::new(202, "Planet Earth", 11, 1)
            .with_duration(vlc_tick_from_ms(33_000_000));

        ds.set_source_shows(vec![show1, show2]);
        let reset_event = ds
            .handle_notification(
                ShowsNotificationKind::ListOfShowsReset,
                None,
                None,
                vlc_tick_from_ms(50),
            )
            .expect("reset notification should succeed");
        assert_eq!(reset_event, ShowsSnapshotEvent::FullReload { item_count: 2 });
        assert_eq!(ds.last_sync_tick(), 50_000);

        ds.select_show_at(1).expect("select second show");
        assert_eq!(ds.selected_show().map(|s| s.library_id), Some(202));

        let updated_show1 = VlcMediaLibraryShow::new(101, "Cosmos: A Spacetime Odyssey", 13, 1);
        let update_event = ds
            .handle_notification(
                ShowsNotificationKind::ShowUpdated,
                Some(updated_show1),
                None,
                vlc_tick_from_ms(100),
            )
            .expect("update notification should succeed");
        assert_eq!(
            update_event,
            ShowsSnapshotEvent::Updated {
                library_id: 101,
                index: 0,
            }
        );
        assert_eq!(
            ds.show_at(0).expect("show 0").name,
            "Cosmos: A Spacetime Odyssey"
        );
        assert_eq!(ds.selected_show().map(|s| s.library_id), Some(202));

        let delete_event = ds
            .handle_notification(
                ShowsNotificationKind::ShowDeleted,
                None,
                Some(101),
                vlc_tick_from_ms(150),
            )
            .expect("delete notification should succeed");
        assert_eq!(
            delete_event,
            ShowsSnapshotEvent::Deleted {
                library_id: 101,
                previous_index: 0,
            }
        );
        assert_eq!(ds.show_count(), 1);
        assert_eq!(ds.selected_index(), Some(0));
        assert_eq!(ds.selected_show().map(|s| s.library_id), Some(202));
    }

    #[test]
    fn disconnected_and_missing_item_errors_are_reported() {
        let mut ds = VlcLibraryShowsDataSource::disconnected();
        let err = ds
            .handle_notification(ShowsNotificationKind::ListOfShowsReset, None, None, VLC_TICK_0)
            .expect_err("disconnected source should reject notifications");
        assert!(matches!(err, VlcError::Generic(_)));

        ds.connect();
        let missing = ds.apply_snapshot_for_changed_item_id(999, true);
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
        assert!(matches!(ds.show_at(0), Err(VlcError::InvalidArg(_))));
    }
}
