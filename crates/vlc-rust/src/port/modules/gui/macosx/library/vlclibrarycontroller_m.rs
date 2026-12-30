//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryController.m`
//! (with public interface declarations from `VLCLibraryController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryController.m`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (with `vlc_media_library.h` types under LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::prelude::*;

/// Defaults key suppressing the "Media Library Unavailable" modal alert.
pub const SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY: &str = "VLCSuppressMediaLibraryFailedAlert";

/// VLC module name checked by `should_use_media_library`.
pub const MEDIA_LIBRARY_MODULE_NAME: &str = "medialibrary";

/// VLC boolean config variable checked by `should_use_media_library`.
pub const MEDIA_LIBRARY_VAR_NAME: &str = "media-library";

/// Notification name emitted when player playback state changes.
pub const NOTIFICATION_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// Notification name emitted when a monitored media library folder changes on disk.
pub const NOTIFICATION_MEDIA_LIBRARY_FOLDER_FS_EVENT: &str = "VLCMediaLibraryFolderFSEvent";

/// Position sentinel matching `addInputItem:atPosition:-1`.
pub const PLAY_QUEUE_APPEND_END: isize = -1;

/// Width in points of the playlist name dialog input field (`NSMakeRect(0, 0, 300, 24)`).
pub const PLAYLIST_NAME_DIALOG_WIDTH: f64 = 300.0;

/// Height in points of the playlist name dialog input field (`NSMakeRect(0, 0, 300, 24)`).
pub const PLAYLIST_NAME_DIALOG_HEIGHT: f64 = 24.0;

/// Sorting criteria mirroring `enum vlc_ml_sorting_criteria_t` from `vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default,
    Alpha,
    Duration,
    InsertionDate,
    LastModificationDate,
    ReleaseDate,
    FileSize,
    Artist,
    Playcount,
    Album,
    Filename,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// History scope mirroring `enum vlc_ml_history_type_t` from `vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlHistoryType {
    Global,
    Local,
    Network,
}

/// Player playback state mirroring `enum vlc_player_state` from `vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerState {
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Folder management operations corresponding to `folder_action_f` and reload.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FolderAction {
    Add,
    Ban,
    Unban,
    Remove,
    Reload,
}

/// Log severity emitted by `VLCLibraryController` (`msg_Info`, `msg_Warn`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryLogLevel {
    Info,
    Warn,
    Err,
}

/// Captured diagnostic log entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryLogEntry {
    pub level: LibraryLogLevel,
    pub message: String,
}

/// Media item managed by the media library (`VLCMediaLibraryMediaItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub title: String,
    pub mrl: String,
}

/// Monitored entry point folder (`VLCMediaLibraryEntryPoint`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: String,
    pub decoded_mrl: String,
}

/// Input item (`VLCInputItem` / `input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    pub item_id: u64,
    pub name: String,
    pub mrl: String,
    pub decoded_mrl: String,
}

/// Play queue entry (`VLCPlayQueueItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueItem {
    pub title: String,
    pub media_library_item: Option<VlcMediaLibraryMediaItem>,
}

/// Media library playlist handle (`VLCMediaLibraryPlaylist`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub display_string: String,
    pub read_only: bool,
}

/// Model backing library browsing, sorting, and filtering (`VLCLibraryModel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryModel {
    pub monitored_folders: Vec<VlcMediaLibraryEntryPoint>,
    pub filter_string: String,
    pub last_sort_criteria: VlcMlSortingCriteria,
    pub last_sort_descending: bool,
    pub sort_history: Vec<(VlcMlSortingCriteria, bool)>,
}

impl VlcLibraryModel {
    pub fn new(monitored_folders: Vec<VlcMediaLibraryEntryPoint>) -> Self {
        Self {
            monitored_folders,
            filter_string: String::new(),
            last_sort_criteria: VlcMlSortingCriteria::Default,
            last_sort_descending: false,
            sort_history: Vec::new(),
        }
    }

    pub fn list_of_monitored_folders(&self) -> &[VlcMediaLibraryEntryPoint] {
        &self.monitored_folders
    }

    pub fn sort_by_criteria(&mut self, criteria: VlcMlSortingCriteria, descending: bool) {
        self.last_sort_criteria = criteria;
        self.last_sort_descending = descending;
        self.sort_history.push((criteria, descending));
    }

    pub fn set_filter_string(&mut self, filter: impl Into<String>) {
        self.filter_string = filter.into();
    }
}

/// Modal alert specification shown when the media library fails to initialize.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryAlertSpec {
    pub message_text: &'static str,
    pub informative_text: &'static str,
    pub ok_button_title: &'static str,
    pub suppression_button_title: &'static str,
}

impl Default for MediaLibraryAlertSpec {
    fn default() -> Self {
        Self {
            message_text: "Media Library Unavailable",
            informative_text: "The media library module could not be loaded. \
                Library features such as browsing your media collection will not be available.",
            ok_button_title: "OK",
            suppression_button_title: "Do not show this message again",
        }
    }
}

/// Parameters and live validation rules for the create/rename playlist dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistNameDialogRequest {
    pub title: String,
    pub informative_text: String,
    pub primary_button_title: String,
    pub cancel_button_title: String,
    pub placeholder: String,
    pub initial_name: Option<String>,
    pub require_name_change: bool,
    pub field_width: f64,
    pub field_height: f64,
}

impl PlaylistNameDialogRequest {
    /// Trims whitespace/newlines and checks whether the entered name is valid
    /// according to `runPlaylistNameDialogWithTitle:`.
    pub fn validate_input(&self, raw_input: &str) -> Option<String> {
        let trimmed = raw_input.trim();
        let current = self.initial_name.as_deref().unwrap_or("").trim();
        if trimmed.is_empty() || (self.require_name_change && trimmed == current) {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    /// Mirrors `primaryButton.enabled` inside the `NSControlTextDidChangeNotification` observer.
    pub fn is_primary_button_enabled(&self, raw_input: &str) -> bool {
        self.validate_input(raw_input).is_some()
    }
}

/// Result returned by a modal playlist name dialog.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DialogResponse {
    Confirmed(String),
    Cancelled,
}

/// Host UI, defaults, configuration, and logging abstraction for macOS integration.
pub trait LibraryHost {
    fn module_exists(&self, module_name: &str) -> bool;
    fn var_inherit_bool(&self, var_name: &str) -> bool;
    fn get_bool_default(&self, key: &str) -> bool;
    fn set_bool_default(&mut self, key: &str, value: bool);
    fn remove_default(&mut self, key: &str);
    /// Presents the alert and returns `true` if the user checked the suppression box.
    fn show_media_library_unavailable_alert(&mut self, spec: &MediaLibraryAlertSpec) -> bool;
    fn run_playlist_name_dialog(&mut self, request: &PlaylistNameDialogRequest) -> DialogResponse;
    fn log(&mut self, level: LibraryLogLevel, message: String);
}

/// Media library and play-queue backend abstraction mirroring `vlc_medialibrary_t`
/// and `VLCPlayQueueController`.
pub trait MediaLibraryBackend {
    fn open_instance(&mut self) -> Option<u64>;
    fn pause_background(&mut self, instance_id: u64);
    fn resume_background(&mut self, instance_id: u64);
    fn get_input_item(&self, instance_id: u64, media_id: i64) -> Option<VlcInputItem>;
    fn add_folder(&mut self, instance_id: u64, mrl: &str) -> VlcResult<()>;
    fn ban_folder(&mut self, instance_id: u64, mrl: &str) -> VlcResult<()>;
    fn unban_folder(&mut self, instance_id: u64, mrl: &str) -> VlcResult<()>;
    fn remove_folder(&mut self, instance_id: u64, mrl: &str) -> VlcResult<()>;
    fn reload_folder(&mut self, instance_id: u64, mrl: &str) -> VlcResult<()>;
    fn clear_history(&mut self, instance_id: u64, history_type: VlcMlHistoryType)
        -> VlcResult<()>;
    fn create_playlist(&mut self, instance_id: u64, name: &str) -> Option<i64>;
    fn append_to_playlist(
        &mut self,
        instance_id: u64,
        playlist_id: i64,
        media_ids: &[i64],
    ) -> VlcResult<()>;
    fn rename_playlist(
        &mut self,
        instance_id: u64,
        playlist_id: i64,
        new_name: &str,
    ) -> VlcResult<()>;
    fn play_queue_items(&self) -> Vec<VlcPlayQueueItem>;
    fn add_input_item_to_play_queue(
        &mut self,
        item: &VlcInputItem,
        position: isize,
        start_playback: bool,
    ) -> VlcResult<()>;
    fn monitored_folders(&self, instance_id: u64) -> Vec<VlcMediaLibraryEntryPoint>;
}

/// Pure-Rust port of `VLCLibraryController`.
#[derive(Debug, Clone)]
pub struct VlcLibraryController {
    library_instance: Option<u64>,
    library_model: Option<VlcLibraryModel>,
    unsorted: bool,
    last_sorting_criteria: VlcMlSortingCriteria,
    descending_library_sorting: bool,
    registered_observers: Vec<&'static str>,
}

impl Default for VlcLibraryController {
    fn default() -> Self {
        Self {
            library_instance: None,
            library_model: None,
            unsorted: false,
            last_sorting_criteria: VlcMlSortingCriteria::Default,
            descending_library_sorting: false,
            registered_observers: Vec::new(),
        }
    }
}

impl VlcLibraryController {
    /// Initializes a new `VlcLibraryController` (`-[VLCLibraryController init]`).
    pub fn new(host: &mut impl LibraryHost, backend: &mut impl MediaLibraryBackend) -> Self {
        let mut controller = Self::default();
        let should_use = controller.should_use_media_library(host);
        if !should_use {
            return controller;
        }

        controller.library_instance = backend.open_instance();

        if controller.library_instance.is_none() && controller.should_use_media_library(host) {
            host.log(
                LibraryLogLevel::Info,
                "VLC runs without media library support".to_string(),
            );

            if !host.get_bool_default(SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY) {
                let suppress =
                    host.show_media_library_unavailable_alert(&MediaLibraryAlertSpec::default());
                if suppress {
                    host.set_bool_default(SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY, true);
                }
            }

            return controller;
        }

        // Reset suppression so the alert reappears if a future load fails.
        host.remove_default(SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY);

        if let Some(instance_id) = controller.library_instance {
            let folders = backend.monitored_folders(instance_id);
            controller.library_model = Some(VlcLibraryModel::new(folders));
            controller.unsorted = true;
            controller
                .registered_observers
                .push(NOTIFICATION_PLAYER_STATE_CHANGED);
            controller
                .registered_observers
                .push(NOTIFICATION_MEDIA_LIBRARY_FOLDER_FS_EVENT);
        }

        controller
    }

    /// Mirrors `-[VLCLibraryController dealloc]`, unregistering observers and releasing the handle.
    pub fn deinit(&mut self) {
        self.registered_observers.clear();
        self.library_instance = None;
    }

    /// Returns whether the media library module is present and enabled (`shouldUseMediaLibrary`).
    pub fn should_use_media_library(&self, host: &impl LibraryHost) -> bool {
        host.module_exists(MEDIA_LIBRARY_MODULE_NAME)
            && host.var_inherit_bool(MEDIA_LIBRARY_VAR_NAME)
    }

    pub fn has_library_instance(&self) -> bool {
        self.library_instance.is_some()
    }

    pub fn library_model(&self) -> Option<&VlcLibraryModel> {
        self.library_model.as_ref()
    }

    pub fn library_model_mut(&mut self) -> Option<&mut VlcLibraryModel> {
        self.library_model.as_mut()
    }

    pub fn unsorted(&self) -> bool {
        self.unsorted
    }

    pub fn last_sorting_criteria(&self) -> VlcMlSortingCriteria {
        self.last_sorting_criteria
    }

    pub fn descending_library_sorting(&self) -> bool {
        self.descending_library_sorting
    }

    pub fn registered_observers(&self) -> &[&'static str] {
        &self.registered_observers
    }

    /// Handles `VLCPlayerStateChanged` (`playbackStateChanged:`).
    pub fn playback_state_changed(
        &self,
        backend: &mut impl MediaLibraryBackend,
        player_state: VlcPlayerState,
    ) {
        let Some(instance_id) = self.library_instance else {
            return;
        };

        if player_state == VlcPlayerState::Playing {
            backend.pause_background(instance_id);
        } else {
            backend.resume_background(instance_id);
        }
    }

    /// Handles `VLCMediaLibraryFolderFSEvent` (`monitoredFolderChanged:`).
    pub fn monitored_folder_changed(
        &self,
        backend: &mut impl MediaLibraryBackend,
        folder_url: &str,
    ) -> VlcResult<()> {
        self.reload_folder_with_file_url(backend, Some(folder_url))
    }

    /// Appends a single media library item to the play queue (`appendItemToPlayQueue:playImmediately:`).
    pub fn append_item_to_play_queue(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        media_item: &VlcMediaLibraryMediaItem,
        play_immediately: bool,
    ) -> VlcResult<()> {
        let instance_id = self.require_instance()?;
        let Some(input_item) = backend.get_input_item(instance_id, media_item.library_id) else {
            host.log(
                LibraryLogLevel::Err,
                format!("No input item found for media id {}", media_item.library_id),
            );
            return Err(VlcError::NotFound(format!(
                "media id {}",
                media_item.library_id
            )));
        };

        backend.add_input_item_to_play_queue(&input_item, PLAY_QUEUE_APPEND_END, play_immediately)
    }

    /// Appends multiple media library items to the play queue
    /// (`appendItemsToPlayQueue:playFirstItemImmediately:`).
    pub fn append_items_to_play_queue(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        media_items: &[VlcMediaLibraryMediaItem],
        play_first_item_immediately: bool,
    ) -> VlcResult<()> {
        let _ = self.require_instance()?;
        for (idx, item) in media_items.iter().enumerate() {
            let play_immediately = idx == 0 && play_first_item_immediately;
            self.append_item_to_play_queue(host, backend, item, play_immediately)?;
        }
        Ok(())
    }

    /// Executes a folder management action (`performFolderAction:withFileUrl:` / `reloadFolderWithFileURL:`).
    pub fn perform_folder_action(
        &self,
        backend: &mut impl MediaLibraryBackend,
        action: FolderAction,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        let instance_id = self.require_instance()?;
        let url = match file_url {
            Some(u) if !u.is_empty() => u,
            _ => return Err(VlcError::InvalidArg("missing file URL".to_string())),
        };

        match action {
            FolderAction::Add => backend.add_folder(instance_id, url),
            FolderAction::Ban => backend.ban_folder(instance_id, url),
            FolderAction::Unban => backend.unban_folder(instance_id, url),
            FolderAction::Remove => backend.remove_folder(instance_id, url),
            FolderAction::Reload => backend.reload_folder(instance_id, url),
        }
    }

    pub fn add_folder_with_file_url(
        &self,
        backend: &mut impl MediaLibraryBackend,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        self.perform_folder_action(backend, FolderAction::Add, file_url)
    }

    pub fn ban_folder_with_file_url(
        &self,
        backend: &mut impl MediaLibraryBackend,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        self.perform_folder_action(backend, FolderAction::Ban, file_url)
    }

    pub fn unban_folder_with_file_url(
        &self,
        backend: &mut impl MediaLibraryBackend,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        self.perform_folder_action(backend, FolderAction::Unban, file_url)
    }

    pub fn remove_folder_with_file_url(
        &self,
        backend: &mut impl MediaLibraryBackend,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        self.perform_folder_action(backend, FolderAction::Remove, file_url)
    }

    pub fn reload_folder_with_file_url(
        &self,
        backend: &mut impl MediaLibraryBackend,
        file_url: Option<&str>,
    ) -> VlcResult<()> {
        self.perform_folder_action(backend, FolderAction::Reload, file_url)
    }

    /// Reloads every monitored entry point whose `decoded_mrl` prefixes one or more
    /// input items (`reloadMediaLibraryFoldersForInputItems:`).
    /// Returns the deduplicated list of entry-point MRLs that were reloaded.
    pub fn reload_media_library_folders_for_input_items(
        &self,
        backend: &mut impl MediaLibraryBackend,
        input_items: &[VlcInputItem],
    ) -> Vec<String> {
        let Some(model) = self.library_model.as_ref() else {
            return Vec::new();
        };

        let entry_points = model.list_of_monitored_folders();
        let mut reload_mrls_seen: HashSet<String> = HashSet::new();
        let mut reload_mrls: Vec<String> = Vec::new();
        let mut checked_item_indices: HashSet<usize> = HashSet::new();

        for entry_point in entry_points {
            for (idx, input_item) in input_items.iter().enumerate() {
                if checked_item_indices.contains(&idx) {
                    continue;
                }

                if input_item
                    .decoded_mrl
                    .starts_with(entry_point.decoded_mrl.as_str())
                {
                    if reload_mrls_seen.insert(entry_point.mrl.clone()) {
                        reload_mrls.push(entry_point.mrl.clone());
                    }
                    checked_item_indices.insert(idx);
                    break;
                }
            }
        }

        for entry_point_mrl in &reload_mrls {
            let _ = self.reload_folder_with_file_url(backend, Some(entry_point_mrl.as_str()));
        }

        reload_mrls
    }

    /// Clears global playback history (`clearHistory`).
    pub fn clear_history(&self, backend: &mut impl MediaLibraryBackend) -> VlcResult<()> {
        let instance_id = self.require_instance()?;
        backend.clear_history(instance_id, VlcMlHistoryType::Global)
    }

    /// Prompts to create a playlist from the current play queue (`showCreatePlaylistDialogForPlayQueue`).
    pub fn show_create_playlist_dialog_for_play_queue(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
    ) {
        let items = backend.play_queue_items();
        self.show_create_playlist_dialog_for_play_queue_items(host, backend, &items);
    }

    /// Prompts to create a playlist from the given play queue items
    /// (`showCreatePlaylistDialogForPlayQueueItems:`).
    pub fn show_create_playlist_dialog_for_play_queue_items(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        items: &[VlcPlayQueueItem],
    ) {
        if items.is_empty() {
            return;
        }

        let Some(playlist_name) = self.run_create_playlist_dialog(host) else {
            return;
        };

        if !self.create_playlist_with_name_from_play_queue_items(
            host,
            backend,
            &playlist_name,
            items,
        ) {
            host.log(
                LibraryLogLevel::Err,
                format!("Failed to create playlist '{playlist_name}' from play queue items"),
            );
        }
    }

    /// Prompts to create a playlist from the given media library items
    /// (`showCreatePlaylistDialogForMediaItems:`).
    pub fn show_create_playlist_dialog_for_media_items(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        media_items: &[VlcMediaLibraryMediaItem],
    ) {
        if media_items.is_empty() {
            return;
        }

        let Some(playlist_name) = self.run_create_playlist_dialog(host) else {
            return;
        };

        if !self.create_playlist_with_name_from_media_items(
            host,
            backend,
            &playlist_name,
            media_items,
        ) {
            host.log(
                LibraryLogLevel::Err,
                format!("Failed to create playlist '{playlist_name}' from media items"),
            );
        }
    }

    /// Prompts to rename a writable playlist (`showRenamePlaylistDialogForPlaylist:`).
    pub fn show_rename_playlist_dialog_for_playlist(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        playlist: Option<&mut VlcMediaLibraryPlaylist>,
    ) {
        let Some(playlist) = playlist else {
            return;
        };
        if playlist.read_only {
            return;
        }

        let Some(playlist_name) = self.run_rename_playlist_dialog_for_playlist(host, playlist)
        else {
            return;
        };

        if let Some(instance_id) = self.library_instance {
            if backend
                .rename_playlist(instance_id, playlist.library_id, &playlist_name)
                .is_ok()
            {
                playlist.display_string = playlist_name;
            }
        }
    }

    /// Runs the modal dialog for creating a new playlist (`runCreatePlaylistDialog`).
    pub fn run_create_playlist_dialog(&self, host: &mut impl LibraryHost) -> Option<String> {
        self.run_playlist_name_dialog(
            host,
            "Create New Playlist",
            "Enter a name for the new playlist:",
            "Create",
            None,
            false,
        )
    }

    /// Runs the modal dialog for renaming an existing playlist
    /// (`runRenamePlaylistDialogForPlaylist:`).
    pub fn run_rename_playlist_dialog_for_playlist(
        &self,
        host: &mut impl LibraryHost,
        playlist: &VlcMediaLibraryPlaylist,
    ) -> Option<String> {
        self.run_playlist_name_dialog(
            host,
            "Rename playlist",
            "Please enter the new playlist name:",
            "Rename",
            Some(&playlist.display_string),
            true,
        )
    }

    /// Builds and executes a playlist-name dialog (`runPlaylistNameDialogWithTitle:...`).
    pub fn run_playlist_name_dialog(
        &self,
        host: &mut impl LibraryHost,
        title: &str,
        informative_text: &str,
        primary_button_title: &str,
        initial_name: Option<&str>,
        require_name_change: bool,
    ) -> Option<String> {
        let request = PlaylistNameDialogRequest {
            title: title.to_string(),
            informative_text: informative_text.to_string(),
            primary_button_title: primary_button_title.to_string(),
            cancel_button_title: "Cancel".to_string(),
            placeholder: "Playlist Name".to_string(),
            initial_name: initial_name.map(str::to_string),
            require_name_change,
            field_width: PLAYLIST_NAME_DIALOG_WIDTH,
            field_height: PLAYLIST_NAME_DIALOG_HEIGHT,
        };

        match host.run_playlist_name_dialog(&request) {
            DialogResponse::Confirmed(raw_input) => request.validate_input(&raw_input),
            DialogResponse::Cancelled => None,
        }
    }

    /// Creates a playlist and appends backing media library items from play queue entries
    /// (`createPlaylistWithName:fromPlayQueueItems:`).
    pub fn create_playlist_with_name_from_play_queue_items(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        playlist_name: &str,
        items: &[VlcPlayQueueItem],
    ) -> bool {
        let Some(instance_id) = self.library_instance else {
            return false;
        };
        if playlist_name.is_empty() {
            return false;
        }

        let Some(playlist_id) = backend.create_playlist(instance_id, playlist_name) else {
            host.log(
                LibraryLogLevel::Err,
                format!("Failed to create playlist with name: {playlist_name}"),
            );
            return false;
        };

        for item in items {
            let Some(media_library_item) = item.media_library_item.as_ref() else {
                host.log(
                    LibraryLogLevel::Warn,
                    format!(
                        "No media library item found for playqueue item with name '{}'",
                        item.title
                    ),
                );
                continue;
            };

            let media_id = media_library_item.library_id;
            if backend
                .append_to_playlist(instance_id, playlist_id, &[media_id])
                .is_err()
            {
                host.log(
                    LibraryLogLevel::Warn,
                    format!("Failed to add media library item {media_id} to playlist"),
                );
            }
        }

        true
    }

    /// Creates a playlist and appends media library items directly
    /// (`createPlaylistWithName:fromMediaItems:`).
    pub fn create_playlist_with_name_from_media_items(
        &self,
        host: &mut impl LibraryHost,
        backend: &mut impl MediaLibraryBackend,
        playlist_name: &str,
        media_items: &[VlcMediaLibraryMediaItem],
    ) -> bool {
        let Some(instance_id) = self.library_instance else {
            return false;
        };
        if playlist_name.is_empty() {
            return false;
        }

        let Some(playlist_id) = backend.create_playlist(instance_id, playlist_name) else {
            host.log(
                LibraryLogLevel::Err,
                format!("Failed to create playlist with name: {playlist_name}"),
            );
            return false;
        };

        let media_ids: Vec<i64> = media_items.iter().map(|m| m.library_id).collect();
        let _ = backend.append_to_playlist(instance_id, playlist_id, &media_ids);
        true
    }

    /// Sorts the library model and records the last sorting state (`sortByCriteria:andDescending:`).
    pub fn sort_by_criteria(&mut self, sort_criteria: VlcMlSortingCriteria, descending: bool) {
        self.unsorted = false;
        self.last_sorting_criteria = sort_criteria;
        self.descending_library_sorting = descending;
        if let Some(model) = self.library_model.as_mut() {
            model.sort_by_criteria(sort_criteria, descending);
        }
    }

    /// Updates the library model filter string (`filterByString:`).
    pub fn filter_by_string(&mut self, filter_string: impl Into<String>) {
        if let Some(model) = self.library_model.as_mut() {
            model.set_filter_string(filter_string);
        }
    }

    fn require_instance(&self) -> VlcResult<u64> {
        self.library_instance
            .ok_or_else(|| VlcError::Generic("VLC_EACCES: media library unavailable".to_string()))
    }
}

impl Drop for VlcLibraryController {
    fn drop(&mut self) {
        self.deinit();
    }
}

/// Self-contained headless host implementation for deterministic pure-Rust usage and tests.
#[derive(Debug, Default)]
pub struct HeadlessLibraryHost {
    pub modules: HashSet<String>,
    pub bool_vars: HashMap<String, bool>,
    pub user_defaults: HashMap<String, bool>,
    pub alerts_shown: Vec<MediaLibraryAlertSpec>,
    pub suppress_alert_on_show: bool,
    pub next_dialog_response: Option<DialogResponse>,
    pub last_dialog_request: Option<PlaylistNameDialogRequest>,
    pub logs: Vec<LibraryLogEntry>,
}

impl HeadlessLibraryHost {
    pub fn with_media_library_enabled() -> Self {
        let mut host = Self::default();
        host.modules.insert(MEDIA_LIBRARY_MODULE_NAME.to_string());
        host.bool_vars
            .insert(MEDIA_LIBRARY_VAR_NAME.to_string(), true);
        host
    }
}

impl LibraryHost for HeadlessLibraryHost {
    fn module_exists(&self, module_name: &str) -> bool {
        self.modules.contains(module_name)
    }

    fn var_inherit_bool(&self, var_name: &str) -> bool {
        self.bool_vars.get(var_name).copied().unwrap_or(false)
    }

    fn get_bool_default(&self, key: &str) -> bool {
        self.user_defaults.get(key).copied().unwrap_or(false)
    }

    fn set_bool_default(&mut self, key: &str, value: bool) {
        self.user_defaults.insert(key.to_string(), value);
    }

    fn remove_default(&mut self, key: &str) {
        self.user_defaults.remove(key);
    }

    fn show_media_library_unavailable_alert(&mut self, spec: &MediaLibraryAlertSpec) -> bool {
        self.alerts_shown.push(spec.clone());
        self.suppress_alert_on_show
    }

    fn run_playlist_name_dialog(&mut self, request: &PlaylistNameDialogRequest) -> DialogResponse {
        self.last_dialog_request = Some(request.clone());
        self.next_dialog_response
            .take()
            .unwrap_or(DialogResponse::Cancelled)
    }

    fn log(&mut self, level: LibraryLogLevel, message: String) {
        self.logs.push(LibraryLogEntry { level, message });
    }
}

/// Recorded folder call in `InMemoryLibraryBackend`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FolderCall {
    pub action: FolderAction,
    pub mrl: String,
}

/// Recorded play-queue insertion in `InMemoryLibraryBackend`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QueuedPlayItem {
    pub item: VlcInputItem,
    pub position: isize,
    pub start_playback: bool,
}

/// Self-contained in-memory backend implementing `MediaLibraryBackend`.
#[derive(Debug)]
pub struct InMemoryLibraryBackend {
    pub instance_available: bool,
    pub next_instance_id: u64,
    pub background_paused: bool,
    pub input_items: HashMap<i64, VlcInputItem>,
    pub folders: Vec<VlcMediaLibraryEntryPoint>,
    pub folder_calls: Vec<FolderCall>,
    pub history_clears: Vec<VlcMlHistoryType>,
    pub playlists: HashMap<i64, (String, Vec<i64>)>,
    pub next_playlist_id: i64,
    pub fail_playlist_create: bool,
    pub fail_playlist_append_ids: HashSet<i64>,
    pub play_queue: Vec<VlcPlayQueueItem>,
    pub queued_calls: Vec<QueuedPlayItem>,
}

impl Default for InMemoryLibraryBackend {
    fn default() -> Self {
        Self {
            instance_available: true,
            next_instance_id: 1,
            background_paused: false,
            input_items: HashMap::new(),
            folders: Vec::new(),
            folder_calls: Vec::new(),
            history_clears: Vec::new(),
            playlists: HashMap::new(),
            next_playlist_id: 1,
            fail_playlist_create: false,
            fail_playlist_append_ids: HashSet::new(),
            play_queue: Vec::new(),
            queued_calls: Vec::new(),
        }
    }
}

impl MediaLibraryBackend for InMemoryLibraryBackend {
    fn open_instance(&mut self) -> Option<u64> {
        if !self.instance_available {
            return None;
        }
        let id = self.next_instance_id;
        self.next_instance_id = self.next_instance_id.saturating_add(1);
        Some(id)
    }

    fn pause_background(&mut self, _instance_id: u64) {
        self.background_paused = true;
    }

    fn resume_background(&mut self, _instance_id: u64) {
        self.background_paused = false;
    }

    fn get_input_item(&self, _instance_id: u64, media_id: i64) -> Option<VlcInputItem> {
        self.input_items.get(&media_id).cloned()
    }

    fn add_folder(&mut self, _instance_id: u64, mrl: &str) -> VlcResult<()> {
        self.folder_calls.push(FolderCall {
            action: FolderAction::Add,
            mrl: mrl.to_string(),
        });
        Ok(())
    }

    fn ban_folder(&mut self, _instance_id: u64, mrl: &str) -> VlcResult<()> {
        self.folder_calls.push(FolderCall {
            action: FolderAction::Ban,
            mrl: mrl.to_string(),
        });
        Ok(())
    }

    fn unban_folder(&mut self, _instance_id: u64, mrl: &str) -> VlcResult<()> {
        self.folder_calls.push(FolderCall {
            action: FolderAction::Unban,
            mrl: mrl.to_string(),
        });
        Ok(())
    }

    fn remove_folder(&mut self, _instance_id: u64, mrl: &str) -> VlcResult<()> {
        self.folder_calls.push(FolderCall {
            action: FolderAction::Remove,
            mrl: mrl.to_string(),
        });
        Ok(())
    }

    fn reload_folder(&mut self, _instance_id: u64, mrl: &str) -> VlcResult<()> {
        self.folder_calls.push(FolderCall {
            action: FolderAction::Reload,
            mrl: mrl.to_string(),
        });
        Ok(())
    }

    fn clear_history(
        &mut self,
        _instance_id: u64,
        history_type: VlcMlHistoryType,
    ) -> VlcResult<()> {
        self.history_clears.push(history_type);
        Ok(())
    }

    fn create_playlist(&mut self, _instance_id: u64, name: &str) -> Option<i64> {
        if self.fail_playlist_create {
            return None;
        }
        let id = self.next_playlist_id;
        self.next_playlist_id = self.next_playlist_id.saturating_add(1);
        self.playlists.insert(id, (name.to_string(), Vec::new()));
        Some(id)
    }

    fn append_to_playlist(
        &mut self,
        _instance_id: u64,
        playlist_id: i64,
        media_ids: &[i64],
    ) -> VlcResult<()> {
        for &id in media_ids {
            if self.fail_playlist_append_ids.contains(&id) {
                return Err(VlcError::Generic(format!("append failed for {id}")));
            }
        }
        let entry = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        entry.1.extend_from_slice(media_ids);
        Ok(())
    }

    fn rename_playlist(
        &mut self,
        _instance_id: u64,
        playlist_id: i64,
        new_name: &str,
    ) -> VlcResult<()> {
        let entry = self
            .playlists
            .get_mut(&playlist_id)
            .ok_or_else(|| VlcError::NotFound(format!("playlist {playlist_id}")))?;
        entry.0 = new_name.to_string();
        Ok(())
    }

    fn play_queue_items(&self) -> Vec<VlcPlayQueueItem> {
        self.play_queue.clone()
    }

    fn add_input_item_to_play_queue(
        &mut self,
        item: &VlcInputItem,
        position: isize,
        start_playback: bool,
    ) -> VlcResult<()> {
        self.queued_calls.push(QueuedPlayItem {
            item: item.clone(),
            position,
            start_playback,
        });
        Ok(())
    }

    fn monitored_folders(&self, _instance_id: u64) -> Vec<VlcMediaLibraryEntryPoint> {
        self.folders.clone()
    }
}

impl fmt::Display for FolderAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Add => f.write_str("add"),
            Self::Ban => f.write_str("ban"),
            Self::Unban => f.write_str("unban"),
            Self::Remove => f.write_str("remove"),
            Self::Reload => f.write_str("reload"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media_item(id: i64, title: &str) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem {
            library_id: id,
            title: title.to_string(),
            mrl: format!("file:///media/{id}.mp4"),
        }
    }

    #[test]
    fn init_failure_alert_suppression_and_reset_on_success() {
        let mut host = HeadlessLibraryHost::with_media_library_enabled();
        host.suppress_alert_on_show = true;
        let mut backend = InMemoryLibraryBackend {
            instance_available: false,
            ..Default::default()
        };

        let failed_ctrl = VlcLibraryController::new(&mut host, &mut backend);
        assert!(!failed_ctrl.has_library_instance());
        assert_eq!(host.alerts_shown.len(), 1);
        assert!(host.get_bool_default(SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY));

        // Second failed init must suppress the alert while the default key is set.
        let failed_again = VlcLibraryController::new(&mut host, &mut backend);
        assert!(!failed_again.has_library_instance());
        assert_eq!(host.alerts_shown.len(), 1);

        // Successful init clears the suppression key and initializes model/observers.
        backend.instance_available = true;
        let ok_ctrl = VlcLibraryController::new(&mut host, &mut backend);
        assert!(ok_ctrl.has_library_instance());
        assert!(!host.get_bool_default(SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY));
        assert!(ok_ctrl.unsorted());
        assert_eq!(
            ok_ctrl.registered_observers(),
            &[
                NOTIFICATION_PLAYER_STATE_CHANGED,
                NOTIFICATION_MEDIA_LIBRARY_FOLDER_FS_EVENT
            ]
        );
    }

    #[test]
    fn play_queue_append_and_background_pause_resume() {
        let mut host = HeadlessLibraryHost::with_media_library_enabled();
        let mut backend = InMemoryLibraryBackend::default();
        backend.input_items.insert(
            10,
            VlcInputItem {
                item_id: 10,
                name: "Track A".to_string(),
                mrl: "file:///a.mp3".to_string(),
                decoded_mrl: "file:///a.mp3".to_string(),
            },
        );
        backend.input_items.insert(
            20,
            VlcInputItem {
                item_id: 20,
                name: "Track B".to_string(),
                mrl: "file:///b.mp3".to_string(),
                decoded_mrl: "file:///b.mp3".to_string(),
            },
        );

        let ctrl = VlcLibraryController::new(&mut host, &mut backend);
        ctrl.playback_state_changed(&mut backend, VlcPlayerState::Playing);
        assert!(backend.background_paused);
        ctrl.playback_state_changed(&mut backend, VlcPlayerState::Paused);
        assert!(!backend.background_paused);

        let items = vec![media_item(10, "Track A"), media_item(20, "Track B")];
        ctrl.append_items_to_play_queue(&mut host, &mut backend, &items, true)
            .expect("items should queue");
        assert_eq!(backend.queued_calls.len(), 2);
        assert!(backend.queued_calls[0].start_playback);
        assert!(!backend.queued_calls[1].start_playback);
        assert_eq!(backend.queued_calls[0].position, PLAY_QUEUE_APPEND_END);

        let missing = media_item(999, "Missing");
        let err = ctrl
            .append_item_to_play_queue(&mut host, &mut backend, &missing, false)
            .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
    }

    #[test]
    fn folder_reload_deduplicates_entry_points_and_matches_prefixes() {
        let mut host = HeadlessLibraryHost::with_media_library_enabled();
        let mut backend = InMemoryLibraryBackend {
            folders: vec![
                VlcMediaLibraryEntryPoint {
                    mrl: "file:///Music".to_string(),
                    decoded_mrl: "file:///Music".to_string(),
                },
                VlcMediaLibraryEntryPoint {
                    mrl: "file:///Videos".to_string(),
                    decoded_mrl: "file:///Videos".to_string(),
                },
            ],
            ..Default::default()
        };

        let ctrl = VlcLibraryController::new(&mut host, &mut backend);
        let input_items = vec![
            VlcInputItem {
                item_id: 1,
                name: "s1".to_string(),
                mrl: "file:///Music/a.flac".to_string(),
                decoded_mrl: "file:///Music/a.flac".to_string(),
            },
            VlcInputItem {
                item_id: 2,
                name: "s2".to_string(),
                mrl: "file:///Music/b.flac".to_string(),
                decoded_mrl: "file:///Music/b.flac".to_string(),
            },
            VlcInputItem {
                item_id: 3,
                name: "other".to_string(),
                mrl: "file:///Tmp/x.mkv".to_string(),
                decoded_mrl: "file:///Tmp/x.mkv".to_string(),
            },
        ];

        let reloaded = ctrl.reload_media_library_folders_for_input_items(&mut backend, &input_items);
        assert_eq!(reloaded, vec!["file:///Music".to_string()]);
        assert_eq!(
            backend.folder_calls,
            vec![FolderCall {
                action: FolderAction::Reload,
                mrl: "file:///Music".to_string()
            }]
        );

        assert!(matches!(
            ctrl.add_folder_with_file_url(&mut backend, None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn playlist_dialogs_create_rename_and_sort_filter_state() {
        let mut host = HeadlessLibraryHost::with_media_library_enabled();
        let mut backend = InMemoryLibraryBackend::default();
        let mut ctrl = VlcLibraryController::new(&mut host, &mut backend);

        // Sort & filter transitions
        ctrl.sort_by_criteria(VlcMlSortingCriteria::Duration, true);
        assert!(!ctrl.unsorted());
        assert_eq!(ctrl.last_sorting_criteria(), VlcMlSortingCriteria::Duration);
        assert!(ctrl.descending_library_sorting());
        ctrl.filter_by_string("jazz");
        assert_eq!(ctrl.library_model().unwrap().filter_string, "jazz");

        // Create playlist from play queue items (including an item without media_library_item)
        host.next_dialog_response = Some(DialogResponse::Confirmed("  Road Trip \n".to_string()));
        let pq_items = vec![
            VlcPlayQueueItem {
                title: "Stream".to_string(),
                media_library_item: None,
            },
            VlcPlayQueueItem {
                title: "Song 1".to_string(),
                media_library_item: Some(media_item(42, "Song 1")),
            },
        ];
        ctrl.show_create_playlist_dialog_for_play_queue_items(&mut host, &mut backend, &pq_items);
        assert_eq!(
            backend.playlists.get(&1),
            Some(&("Road Trip".to_string(), vec![42]))
        );

        // Rename rejects identical trimmed name, accepts changed name, ignores read-only playlists
        let mut pl = VlcMediaLibraryPlaylist {
            library_id: 1,
            display_string: "Road Trip".to_string(),
            read_only: false,
        };
        host.next_dialog_response = Some(DialogResponse::Confirmed("  Road Trip ".to_string()));
        ctrl.show_rename_playlist_dialog_for_playlist(&mut host, &mut backend, Some(&mut pl));
        assert_eq!(pl.display_string, "Road Trip");

        host.next_dialog_response = Some(DialogResponse::Confirmed("Night Drive".to_string()));
        ctrl.show_rename_playlist_dialog_for_playlist(&mut host, &mut backend, Some(&mut pl));
        assert_eq!(pl.display_string, "Night Drive");
        assert_eq!(backend.playlists.get(&1).unwrap().0, "Night Drive");

        pl.read_only = true;
        host.next_dialog_response = Some(DialogResponse::Confirmed("Blocked".to_string()));
        ctrl.show_rename_playlist_dialog_for_playlist(&mut host, &mut backend, Some(&mut pl));
        assert_eq!(pl.display_string, "Night Drive");
    }
}
