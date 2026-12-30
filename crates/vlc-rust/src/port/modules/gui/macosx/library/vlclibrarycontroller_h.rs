//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryController.h`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCLibraryController.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)
//!
//! This module ports the `VLCLibraryController` interface, forward-declared
//! media-library / play-queue / input-item descriptors, `vlc_ml_sorting_criteria_t`,
//! folder management state transitions, play-queue appending, playlist creation and
//! renaming validation, and sorting/filtering state into safe, self-contained Rust.

use std::collections::{BTreeMap, BTreeSet};

use crate::prelude::*;

/// VLC C return code for success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// VLC C return code for generic errors (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;
/// VLC C return code when an item is missing (`VLC_ENOENT`).
pub const VLC_ENOENT: i32 = -2;
/// VLC C return code for invalid arguments (`VLC_EINVAL`).
pub const VLC_EINVAL: i32 = -4;
/// VLC C return code when the media library is unavailable (`VLC_EACCES`).
pub const VLC_EACCES: i32 = -5;

/// User-defaults key suppressing the unavailable media library alert.
pub const VLC_SUPPRESS_MEDIA_LIBRARY_FAILED_ALERT_KEY: &str =
    "VLCSuppressMediaLibraryFailedAlert";
/// Notification name posted when player state changes (`VLCPlayerStateChanged`).
pub const VLC_PLAYER_STATE_CHANGED_NOTIFICATION: &str = "VLCPlayerStateChanged";
/// Notification name posted on monitored folder filesystem events (`VLCMediaLibraryFolderFSEvent`).
pub const VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT_NOTIFICATION: &str =
    "VLCMediaLibraryFolderFSEvent";
/// VLC module name for the SQLite media library (`"medialibrary"`).
pub const VLC_MEDIA_LIBRARY_MODULE_NAME: &str = "medialibrary";
/// VLC boolean config option enabling the media library (`"media-library"`).
pub const VLC_MEDIA_LIBRARY_OPTION_NAME: &str = "media-library";

/// Converts a VLC integer status code into a [`VlcResult<()>`].
pub fn vlc_status_to_result(code: i32, context: &str) -> VlcResult<()> {
    match code {
        VLC_SUCCESS => Ok(()),
        VLC_ENOENT => Err(VlcError::NotFound(context.to_owned())),
        VLC_EINVAL => Err(VlcError::InvalidArg(context.to_owned())),
        VLC_EACCES => Err(VlcError::Unsupported(format!(
            "media library unavailable: {context}"
        ))),
        _ => Err(VlcError::Generic(format!("{context} (code {code})"))),
    }
}

/// Mirror of `enum vlc_ml_sorting_criteria_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    /// Default sorting (track/disc order for album tracks, alphabetical otherwise).
    #[default]
    Default = 0,
    /// Alphabetical order (`VLC_ML_SORTING_ALPHA`).
    Alpha = 1,
    /// Media duration (`VLC_ML_SORTING_DURATION`).
    Duration = 2,
    /// Insertion timestamp (`VLC_ML_SORTING_INSERTIONDATE`).
    InsertionDate = 3,
    /// Last modification timestamp (`VLC_ML_SORTING_LASTMODIFICATIONDATE`).
    LastModificationDate = 4,
    /// Release date (`VLC_ML_SORTING_RELEASEDATE`).
    ReleaseDate = 5,
    /// File size (`VLC_ML_SORTING_FILESIZE`).
    FileSize = 6,
    /// Artist name (`VLC_ML_SORTING_ARTIST`).
    Artist = 7,
    /// Play count (`VLC_ML_SORTING_PLAYCOUNT`).
    PlayCount = 8,
    /// Album name (`VLC_ML_SORTING_ALBUM`).
    Album = 9,
    /// Filename (`VLC_ML_SORTING_FILENAME`).
    Filename = 10,
    /// Track number (`VLC_ML_SORTING_TRACKNUMBER`).
    TrackNumber = 11,
    /// User rating (`VLC_ML_SORTING_RATING`).
    Rating = 12,
    /// Track number, album, and release year (`VLC_ML_SORTING_TRACKNUMBER_ALBUM_RELEASE_YEAR`).
    TrackNumberAlbumReleaseYear = 13,
}

impl TryFrom<u32> for VlcMlSortingCriteria {
    type Error = VlcError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Default),
            1 => Ok(Self::Alpha),
            2 => Ok(Self::Duration),
            3 => Ok(Self::InsertionDate),
            4 => Ok(Self::LastModificationDate),
            5 => Ok(Self::ReleaseDate),
            6 => Ok(Self::FileSize),
            7 => Ok(Self::Artist),
            8 => Ok(Self::PlayCount),
            9 => Ok(Self::Album),
            10 => Ok(Self::Filename),
            11 => Ok(Self::TrackNumber),
            12 => Ok(Self::Rating),
            13 => Ok(Self::TrackNumberAlbumReleaseYear),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown vlc_ml_sorting_criteria_t discriminant: {value}"
            ))),
        }
    }
}

/// Mirror of `enum vlc_ml_history_type_t` from `include/vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlHistoryType {
    #[default]
    Global = 0,
    Local = 1,
    Network = 2,
}

/// Player playback state observed by [`VlcLibraryController::handle_playback_state_changed`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryPlaybackState {
    #[default]
    Stopped,
    Playing,
    Paused,
    Stopping,
}

/// Folder action corresponding to `folder_action_f` in `VLCLibraryController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcFolderAction {
    Add,
    Ban,
    Unban,
    Remove,
    Reload,
}

/// Monitored folder status tracked by the media library.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryEntryPoint {
    /// Original MRL (`entryPoint.MRL`), e.g. `"file:///Users/alice/Music"`.
    pub mrl: String,
    /// Percent-decoded MRL (`entryPoint.decodedMRL`), e.g. `"/Users/alice/Music"`.
    pub decoded_mrl: String,
    /// Whether this entry point is currently banned from discovery.
    pub is_banned: bool,
    /// Whether this folder currently exists / is present.
    pub is_present: bool,
    /// Number of times a reload has been triggered for this folder.
    pub reload_count: u64,
}

impl VlcMediaLibraryEntryPoint {
    /// Creates a monitored entry point from an MRL and decoded path.
    pub fn new(mrl: impl Into<String>, decoded_mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            decoded_mrl: decoded_mrl.into(),
            is_banned: false,
            is_present: true,
            reload_count: 0,
        }
    }
}

/// Pure-Rust representation of forward-declared `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputItem {
    /// Item MRL.
    pub mrl: String,
    /// Decoded MRL used for prefix matching against monitored entry points.
    pub decoded_mrl: String,
    /// Display name/title.
    pub title: String,
    /// Duration in VLC ticks (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
    /// Attached metadata dictionary.
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a new input item descriptor.
    pub fn new(
        mrl: impl Into<String>,
        decoded_mrl: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            decoded_mrl: decoded_mrl.into(),
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of forward-declared `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    /// Unique media-library item ID (`libraryID`).
    pub library_id: i64,
    /// Media title.
    pub title: String,
    /// Optional resolved MRL / input URI.
    pub mrl: Option<String>,
    /// Media duration in VLC ticks.
    pub duration: VlcTick,
    /// Associated metadata fields.
    pub meta: VlcMeta,
}

impl VlcMediaLibraryMediaItem {
    /// Creates a media-library item descriptor with the given ID and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            mrl: None,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    /// Builder helper attaching an MRL.
    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.mrl = Some(mrl.into());
        self
    }

    /// Builder helper attaching a duration in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

/// Pure-Rust representation of forward-declared `VLCPlayQueueItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlayQueueItem {
    /// Display title of the queue item.
    pub title: String,
    /// Optional MRL of the queue item.
    pub mrl: Option<String>,
    /// Optional backing media-library item (`item.mediaLibraryItem`).
    pub media_library_item: Option<VlcMediaLibraryMediaItem>,
}

impl VlcPlayQueueItem {
    /// Creates a play-queue item backed by a media-library item.
    pub fn from_media_item(media_item: VlcMediaLibraryMediaItem) -> Self {
        Self {
            title: media_item.title.clone(),
            mrl: media_item.mrl.clone(),
            media_library_item: Some(media_item),
        }
    }

    /// Creates a standalone play-queue item with no backing media-library record.
    pub fn unbacked(title: impl Into<String>, mrl: Option<String>) -> Self {
        Self {
            title: title.into(),
            mrl,
            media_library_item: None,
        }
    }
}

/// Pure-Rust representation of forward-declared `VLCMediaLibraryPlaylist`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryPlaylist {
    /// Unique playlist identifier (`libraryID`).
    pub library_id: i64,
    /// Playlist display name (`displayString`).
    pub name: String,
    /// Whether the playlist is read-only (`playlist.readOnly`).
    pub read_only: bool,
    /// Ordered list of media IDs belonging to this playlist.
    pub media_ids: Vec<i64>,
}

impl VlcMediaLibraryPlaylist {
    /// Creates a new playlist descriptor.
    pub fn new(library_id: i64, name: impl Into<String>, read_only: bool) -> Self {
        Self {
            library_id,
            name: name.into(),
            read_only,
            media_ids: Vec::new(),
        }
    }

    /// Renames the playlist if writable and the trimmed name is non-empty.
    pub fn rename_to(&mut self, new_name: &str) -> bool {
        if self.read_only {
            return false;
        }
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed == self.name.trim() {
            return false;
        }
        self.name = trimmed.to_owned();
        true
    }
}

/// Pure-Rust representation of forward-declared `VLCLibraryModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryModel {
    /// Monitored folder entry points (`listOfMonitoredFolders`).
    pub monitored_folders: Vec<VlcMediaLibraryEntryPoint>,
    /// Active text filter (`filterString`).
    pub filter_string: String,
    /// Current sorting criteria.
    pub sort_criteria: VlcMlSortingCriteria,
    /// Whether sorting is descending.
    pub descending_sorting: bool,
    /// Whether any explicit sort has been applied yet.
    pub unsorted: bool,
}

impl Default for VlcLibraryModel {
    fn default() -> Self {
        Self {
            monitored_folders: Vec::new(),
            filter_string: String::new(),
            sort_criteria: VlcMlSortingCriteria::Default,
            descending_sorting: false,
            unsorted: true,
        }
    }
}

impl VlcLibraryModel {
    /// Creates an empty initialized library model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies sorting parameters to the model (`-[VLCLibraryModel sortByCriteria:andDescending:]`).
    pub fn sort_by_criteria(&mut self, sort_criteria: VlcMlSortingCriteria, descending: bool) {
        self.unsorted = false;
        self.sort_criteria = sort_criteria;
        self.descending_sorting = descending;
    }

    /// Updates the model filter string (`self.libraryModel.filterString = filterString`).
    pub fn set_filter_string(&mut self, filter_string: impl Into<String>) {
        self.filter_string = filter_string.into();
    }
}

/// Kind of playlist dialog triggered by [`VlcLibraryController`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistDialogRequest {
    /// Create a new playlist from play-queue items (`showCreatePlaylistDialogForPlayQueueItems:`).
    CreateFromPlayQueue { item_count: usize },
    /// Create a new playlist from media-library items (`showCreatePlaylistDialogForMediaItems:`).
    CreateFromMediaItems { media_ids: Vec<i64> },
    /// Rename an existing playlist (`showRenamePlaylistDialogForPlaylist:`).
    RenamePlaylist {
        playlist_id: i64,
        current_name: String,
    },
}

/// Validates and normalizes a playlist name entered into a create/rename dialog.
///
/// Mirrors `-[VLCLibraryController runPlaylistNameDialogWithTitle:...]`:
/// whitespace and newlines are trimmed; empty names return `None`; when
/// `require_name_change` is `true`, names identical to `initial_name` (after
/// trimming) also return `None`.
pub fn validate_playlist_dialog_name(
    raw_input: &str,
    initial_name: Option<&str>,
    require_name_change: bool,
) -> Option<String> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let current = initial_name.unwrap_or("").trim();
    if require_name_change && trimmed == current {
        return None;
    }
    Some(trimmed.to_owned())
}

/// Decodes a `file://` URL or returns a best-effort path string for prefix matching.
fn decode_file_url_path(file_url: &str) -> String {
    let stripped = file_url.strip_prefix("file://").unwrap_or(file_url);
    let bytes = stripped.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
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

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust controller mirroring `@interface VLCLibraryController : NSObject`.
#[derive(Debug, Clone)]
pub struct VlcLibraryController {
    media_library_module_available: bool,
    media_library_enabled: bool,
    library_instance_active: bool,
    library_model: Option<VlcLibraryModel>,
    unsorted: bool,
    last_sorting_criteria: VlcMlSortingCriteria,
    descending_library_sorting: bool,
    background_paused: bool,
    play_queue: Vec<VlcPlayQueueItem>,
    immediate_play_index: Option<usize>,
    known_media_ids: BTreeSet<i64>,
    playlists: BTreeMap<i64, VlcMediaLibraryPlaylist>,
    next_playlist_id: i64,
    cleared_history_types: Vec<VlcMlHistoryType>,
    reloaded_folder_urls: Vec<String>,
    pending_dialog_requests: Vec<PlaylistDialogRequest>,
    queued_dialog_responses: Vec<Option<String>>,
}

impl Default for VlcLibraryController {
    fn default() -> Self {
        Self::new(true, true)
    }
}

impl VlcLibraryController {
    /// Initializes a controller mirroring `-[VLCLibraryController init]`.
    ///
    /// When `module_available` and `media_library_enabled` are both `true`, an
    /// active library instance and [`VlcLibraryModel`] are attached and
    /// `unsorted` starts as `true`.
    pub fn new(module_available: bool, media_library_enabled: bool) -> Self {
        let should_use = module_available && media_library_enabled;
        Self {
            media_library_module_available: module_available,
            media_library_enabled,
            library_instance_active: should_use,
            library_model: if should_use {
                Some(VlcLibraryModel::new())
            } else {
                None
            },
            unsorted: true,
            last_sorting_criteria: VlcMlSortingCriteria::Default,
            descending_library_sorting: false,
            background_paused: false,
            play_queue: Vec::new(),
            immediate_play_index: None,
            known_media_ids: BTreeSet::new(),
            playlists: BTreeMap::new(),
            next_playlist_id: 1,
            cleared_history_types: Vec::new(),
            reloaded_folder_urls: Vec::new(),
            pending_dialog_requests: Vec::new(),
            queued_dialog_responses: Vec::new(),
        }
    }

    /// Returns `@property (readonly) BOOL shouldUseMediaLibrary`.
    pub fn should_use_media_library(&self) -> bool {
        self.media_library_module_available && self.media_library_enabled
    }

    /// Returns `@property (readonly, nullable) VLCLibraryModel *libraryModel`.
    pub fn library_model(&self) -> Option<&VlcLibraryModel> {
        self.library_model.as_ref()
    }

    /// Mutable accessor for the underlying [`VlcLibraryModel`], if active.
    pub fn library_model_mut(&mut self) -> Option<&mut VlcLibraryModel> {
        self.library_model.as_mut()
    }

    /// Returns `@property (readonly) BOOL unsorted`.
    pub fn unsorted(&self) -> bool {
        self.unsorted
    }

    /// Returns `@property (readonly) enum vlc_ml_sorting_criteria_t lastSortingCriteria`.
    pub fn last_sorting_criteria(&self) -> VlcMlSortingCriteria {
        self.last_sorting_criteria
    }

    /// Returns `@property (readonly) bool descendingLibrarySorting`.
    pub fn descending_library_sorting(&self) -> bool {
        self.descending_library_sorting
    }

    /// Registers a media ID as resolvable via `vlc_ml_get_input_item` for queue operations.
    pub fn register_media_id(&mut self, media_id: i64) {
        if media_id > 0 {
            self.known_media_ids.insert(media_id);
        }
    }

    /// Whether background media-library discovery/analysis is currently paused.
    pub fn is_background_paused(&self) -> bool {
        self.background_paused
    }

    /// Mirrors `playbackStateChanged:` — pauses background operations while playing.
    pub fn handle_playback_state_changed(&mut self, state: VlcLibraryPlaybackState) {
        if !self.library_instance_active {
            return;
        }
        self.background_paused = matches!(state, VlcLibraryPlaybackState::Playing);
    }

    /// Mirrors `monitoredFolderChanged:` — triggers folder reload for `folder_url`.
    pub fn handle_monitored_folder_changed(&mut self, folder_url: Option<&str>) -> i32 {
        self.reload_folder_with_file_url(folder_url)
    }

    /// Returns the current play queue items.
    pub fn play_queue(&self) -> &[VlcPlayQueueItem] {
        &self.play_queue
    }

    /// Returns the index in the play queue selected for immediate playback, if any.
    pub fn immediate_play_index(&self) -> Option<usize> {
        self.immediate_play_index
    }

    /// Replaces the current play queue items (for testing/integration).
    pub fn set_play_queue(&mut self, items: Vec<VlcPlayQueueItem>) {
        self.play_queue = items;
        self.immediate_play_index = None;
    }

    /// Mirrors `- (int)appendItemToPlayQueue:(VLCMediaLibraryMediaItem *)mediaItem playImmediately:(BOOL)playImmediately`.
    ///
    /// Returns [`VLC_EACCES`] if the media library is inactive, [`VLC_ENOENT`] if the
    /// item cannot be resolved (non-positive `library_id`, or unregistered when a
    /// known-ID catalog is populated), and [`VLC_SUCCESS`] on success.
    pub fn append_item_to_play_queue(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
        play_immediately: bool,
    ) -> i32 {
        if !self.library_instance_active {
            return VLC_EACCES;
        }
        if media_item.library_id <= 0
            || (!self.known_media_ids.is_empty()
                && !self.known_media_ids.contains(&media_item.library_id))
        {
            return VLC_ENOENT;
        }
        let insert_idx = self.play_queue.len();
        self.play_queue
            .push(VlcPlayQueueItem::from_media_item(media_item.clone()));
        if play_immediately {
            self.immediate_play_index = Some(insert_idx);
        }
        VLC_SUCCESS
    }

    /// Mirrors `- (int)appendItemsToPlayQueue:(NSArray<VLCMediaLibraryMediaItem *> *)mediaItemArray playFirstItemImmediately:(BOOL)playFirstItemImmediately`.
    pub fn append_items_to_play_queue(
        &mut self,
        media_items: &[VlcMediaLibraryMediaItem],
        play_first_item_immediately: bool,
    ) -> i32 {
        if !self.library_instance_active {
            return VLC_EACCES;
        }
        let mut ret = VLC_SUCCESS;
        for (idx, item) in media_items.iter().enumerate() {
            let play_now = idx == 0 && play_first_item_immediately;
            ret = self.append_item_to_play_queue(item, play_now);
            if ret != VLC_SUCCESS {
                break;
            }
        }
        ret
    }

    /// Mirrors `- (void)reloadMediaLibraryFoldersForInputItems:(NSArray<VLCInputItem *> *)inputItems`.
    pub fn reload_media_library_folders_for_input_items(
        &mut self,
        input_items: &[VlcInputItem],
    ) {
        let Some(model) = self.library_model.as_ref() else {
            return;
        };

        let mut reload_mrls: Vec<String> = Vec::new();
        let mut reload_seen: BTreeSet<String> = BTreeSet::new();
        let mut checked_item_indices: BTreeSet<usize> = BTreeSet::new();

        for entry_point in &model.monitored_folders {
            for (idx, item) in input_items.iter().enumerate() {
                if checked_item_indices.contains(&idx) {
                    continue;
                }
                if item.decoded_mrl.starts_with(&entry_point.decoded_mrl) {
                    if reload_seen.insert(entry_point.mrl.clone()) {
                        reload_mrls.push(entry_point.mrl.clone());
                    }
                    checked_item_indices.insert(idx);
                    break;
                }
            }
        }

        for mrl in reload_mrls {
            let _ = self.reload_folder_with_file_url(Some(&mrl));
        }
    }

    /// Mirrors `- (int)addFolderWithFileURL:(NSURL *)fileURL`.
    pub fn add_folder_with_file_url(&mut self, file_url: Option<&str>) -> i32 {
        self.perform_folder_action(VlcFolderAction::Add, file_url)
    }

    /// Mirrors `- (int)banFolderWithFileURL:(NSURL *)fileURL`.
    pub fn ban_folder_with_file_url(&mut self, file_url: Option<&str>) -> i32 {
        self.perform_folder_action(VlcFolderAction::Ban, file_url)
    }

    /// Mirrors `- (int)unbanFolderWithFileURL:(NSURL *)fileURL`.
    pub fn unban_folder_with_file_url(&mut self, file_url: Option<&str>) -> i32 {
        self.perform_folder_action(VlcFolderAction::Unban, file_url)
    }

    /// Mirrors `- (int)removeFolderWithFileURL:(NSURL *)fileURL`.
    pub fn remove_folder_with_file_url(&mut self, file_url: Option<&str>) -> i32 {
        self.perform_folder_action(VlcFolderAction::Remove, file_url)
    }

    /// Mirrors `- (int)reloadFolderWithFileURL:(NSURL *)fileURL`.
    pub fn reload_folder_with_file_url(&mut self, file_url: Option<&str>) -> i32 {
        self.perform_folder_action(VlcFolderAction::Reload, file_url)
    }

    /// Shared folder-action dispatcher mirroring `performFolderAction:withFileUrl:`.
    pub fn perform_folder_action(
        &mut self,
        action: VlcFolderAction,
        file_url: Option<&str>,
    ) -> i32 {
        if !self.library_instance_active {
            return VLC_EACCES;
        }
        let Some(url) = file_url.map(str::trim).filter(|u| !u.is_empty()) else {
            return VLC_EINVAL;
        };
        let Some(model) = self.library_model.as_mut() else {
            return VLC_EACCES;
        };

        let decoded = decode_file_url_path(url);
        match action {
            VlcFolderAction::Add => {
                if let Some(ep) = model
                    .monitored_folders
                    .iter_mut()
                    .find(|ep| ep.mrl == url)
                {
                    ep.is_banned = false;
                    ep.is_present = true;
                } else {
                    model
                        .monitored_folders
                        .push(VlcMediaLibraryEntryPoint::new(url, decoded));
                }
            }
            VlcFolderAction::Ban => {
                if let Some(ep) = model
                    .monitored_folders
                    .iter_mut()
                    .find(|ep| ep.mrl == url)
                {
                    ep.is_banned = true;
                } else {
                    let mut ep = VlcMediaLibraryEntryPoint::new(url, decoded);
                    ep.is_banned = true;
                    model.monitored_folders.push(ep);
                }
            }
            VlcFolderAction::Unban => {
                if let Some(ep) = model
                    .monitored_folders
                    .iter_mut()
                    .find(|ep| ep.mrl == url)
                {
                    ep.is_banned = false;
                }
            }
            VlcFolderAction::Remove => {
                model.monitored_folders.retain(|ep| ep.mrl != url);
            }
            VlcFolderAction::Reload => {
                self.reloaded_folder_urls.push(url.to_owned());
                if let Some(ep) = model
                    .monitored_folders
                    .iter_mut()
                    .find(|ep| ep.mrl == url)
                {
                    ep.reload_count = ep.reload_count.saturating_add(1);
                }
            }
        }
        VLC_SUCCESS
    }

    /// Returns all folder URLs passed to `reload_folder_with_file_url` in call order.
    pub fn reloaded_folder_urls(&self) -> &[String] {
        &self.reloaded_folder_urls
    }

    /// Mirrors `- (int)clearHistory`.
    pub fn clear_history(&mut self) -> i32 {
        if !self.library_instance_active {
            return VLC_EACCES;
        }
        self.cleared_history_types.push(VlcMlHistoryType::Global);
        VLC_SUCCESS
    }

    /// Returns history scopes cleared via [`Self::clear_history`].
    pub fn cleared_history_types(&self) -> &[VlcMlHistoryType] {
        &self.cleared_history_types
    }

    /// Queues a simulated user response for the next playlist dialog invocation.
    ///
    /// Pass `Some(name)` to simulate clicking the primary button with `name`, or
    /// `None` to simulate cancelling the modal dialog.
    pub fn enqueue_dialog_response(&mut self, response: Option<String>) {
        self.queued_dialog_responses.push(response);
    }

    /// Returns recorded playlist dialog requests emitted when no scripted response was queued.
    pub fn pending_dialog_requests(&self) -> &[PlaylistDialogRequest] {
        &self.pending_dialog_requests
    }

    /// Returns all playlists created or registered in the controller.
    pub fn playlists(&self) -> &BTreeMap<i64, VlcMediaLibraryPlaylist> {
        &self.playlists
    }

    /// Inserts an existing playlist into the controller's store.
    pub fn insert_playlist(&mut self, playlist: VlcMediaLibraryPlaylist) {
        if playlist.library_id >= self.next_playlist_id {
            self.next_playlist_id = playlist.library_id.saturating_add(1);
        }
        self.playlists.insert(playlist.library_id, playlist);
    }

    /// Mirrors `- (void)showCreatePlaylistDialogForPlayQueue`.
    pub fn show_create_playlist_dialog_for_play_queue(&mut self) {
        let items = self.play_queue.clone();
        self.show_create_playlist_dialog_for_play_queue_items(&items);
    }

    /// Mirrors `- (void)showCreatePlaylistDialogForPlayQueueItems:(NSArray<VLCPlayQueueItem *> *)items`.
    pub fn show_create_playlist_dialog_for_play_queue_items(
        &mut self,
        items: &[VlcPlayQueueItem],
    ) {
        if items.is_empty() {
            return;
        }
        let Some(raw_name) = self.consume_dialog_response(PlaylistDialogRequest::CreateFromPlayQueue {
            item_count: items.len(),
        }) else {
            return;
        };
        let Some(playlist_name) = validate_playlist_dialog_name(&raw_name, None, false) else {
            return;
        };
        let _ = self.create_playlist_from_play_queue_items(&playlist_name, items);
    }

    /// Mirrors `- (void)showCreatePlaylistDialogForMediaItems:(NSArray<VLCMediaLibraryMediaItem *> *)mediaItems`.
    pub fn show_create_playlist_dialog_for_media_items(
        &mut self,
        media_items: &[VlcMediaLibraryMediaItem],
    ) {
        if media_items.is_empty() {
            return;
        }
        let media_ids = media_items.iter().map(|m| m.library_id).collect();
        let Some(raw_name) =
            self.consume_dialog_response(PlaylistDialogRequest::CreateFromMediaItems { media_ids })
        else {
            return;
        };
        let Some(playlist_name) = validate_playlist_dialog_name(&raw_name, None, false) else {
            return;
        };
        let _ = self.create_playlist_from_media_items(&playlist_name, media_items);
    }

    /// Mirrors `- (void)showRenamePlaylistDialogForPlaylist:(VLCMediaLibraryPlaylist *)playlist`.
    pub fn show_rename_playlist_dialog_for_playlist(
        &mut self,
        playlist: &VlcMediaLibraryPlaylist,
    ) {
        if playlist.read_only {
            return;
        }
        let Some(raw_name) =
            self.consume_dialog_response(PlaylistDialogRequest::RenamePlaylist {
                playlist_id: playlist.library_id,
                current_name: playlist.name.clone(),
            })
        else {
            return;
        };
        let Some(new_name) =
            validate_playlist_dialog_name(&raw_name, Some(&playlist.name), true)
        else {
            return;
        };
        if let Some(stored) = self.playlists.get_mut(&playlist.library_id) {
            let _ = stored.rename_to(&new_name);
        } else {
            let mut updated = playlist.clone();
            if updated.rename_to(&new_name) {
                self.insert_playlist(updated);
            }
        }
    }

    /// Creates a playlist from play-queue items, skipping items without a backing media-library ID.
    pub fn create_playlist_from_play_queue_items(
        &mut self,
        playlist_name: &str,
        items: &[VlcPlayQueueItem],
    ) -> bool {
        if !self.library_instance_active || playlist_name.trim().is_empty() {
            return false;
        }
        let playlist_id = self.next_playlist_id;
        self.next_playlist_id = self.next_playlist_id.saturating_add(1);
        let mut playlist =
            VlcMediaLibraryPlaylist::new(playlist_id, playlist_name.trim(), false);
        for item in items {
            if let Some(media) = &item.media_library_item {
                playlist.media_ids.push(media.library_id);
            }
        }
        self.playlists.insert(playlist_id, playlist);
        true
    }

    /// Creates a playlist from media-library items.
    pub fn create_playlist_from_media_items(
        &mut self,
        playlist_name: &str,
        media_items: &[VlcMediaLibraryMediaItem],
    ) -> bool {
        if !self.library_instance_active || playlist_name.trim().is_empty() {
            return false;
        }
        let playlist_id = self.next_playlist_id;
        self.next_playlist_id = self.next_playlist_id.saturating_add(1);
        let mut playlist =
            VlcMediaLibraryPlaylist::new(playlist_id, playlist_name.trim(), false);
        playlist.media_ids = media_items.iter().map(|m| m.library_id).collect();
        self.playlists.insert(playlist_id, playlist);
        true
    }

    /// Mirrors `- (void)sortByCriteria:(enum vlc_ml_sorting_criteria_t)sortCriteria andDescending:(bool)descending`.
    pub fn sort_by_criteria(&mut self, sort_criteria: VlcMlSortingCriteria, descending: bool) {
        self.unsorted = false;
        self.last_sorting_criteria = sort_criteria;
        self.descending_library_sorting = descending;
        if let Some(model) = self.library_model.as_mut() {
            model.sort_by_criteria(sort_criteria, descending);
        }
    }

    /// Mirrors `- (void)filterByString:(NSString *)filterString`.
    pub fn filter_by_string(&mut self, filter_string: &str) {
        if let Some(model) = self.library_model.as_mut() {
            model.set_filter_string(filter_string);
        }
    }

    fn consume_dialog_response(&mut self, request: PlaylistDialogRequest) -> Option<String> {
        if self.queued_dialog_responses.is_empty() {
            self.pending_dialog_requests.push(request);
            return None;
        }
        self.queued_dialog_responses.remove(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_sorting_filtering_contract() {
        let mut disabled = VlcLibraryController::new(true, false);
        assert!(!disabled.should_use_media_library());
        assert!(disabled.library_model().is_none());
        assert!(disabled.unsorted());
        assert_eq!(disabled.clear_history(), VLC_EACCES);

        let mut controller = VlcLibraryController::default();
        assert!(controller.should_use_media_library());
        assert!(controller.library_model().is_some());
        assert!(controller.unsorted());
        assert_eq!(
            controller.last_sorting_criteria(),
            VlcMlSortingCriteria::Default
        );
        assert!(!controller.descending_library_sorting());

        controller.sort_by_criteria(VlcMlSortingCriteria::ReleaseDate, true);
        controller.filter_by_string("live session");

        assert!(!controller.unsorted());
        assert_eq!(
            controller.last_sorting_criteria(),
            VlcMlSortingCriteria::ReleaseDate
        );
        assert!(controller.descending_library_sorting());

        let model = controller.library_model().expect("active library model");
        assert_eq!(model.filter_string, "live session");
        assert_eq!(model.sort_criteria, VlcMlSortingCriteria::ReleaseDate);
        assert!(model.descending_sorting);
        assert!(!model.unsorted);
    }

    #[test]
    fn play_queue_append_and_playback_background_control() {
        let mut controller = VlcLibraryController::default();
        controller.register_media_id(10);
        controller.register_media_id(20);

        let missing = VlcMediaLibraryMediaItem::new(999, "Missing");
        assert_eq!(
            controller.append_item_to_play_queue(&missing, true),
            VLC_ENOENT
        );

        let items = vec![
            VlcMediaLibraryMediaItem::new(10, "Track One").with_duration(vlc_tick_from_sec(180)),
            VlcMediaLibraryMediaItem::new(20, "Track Two").with_duration(vlc_tick_from_sec(210)),
        ];
        assert_eq!(
            controller.append_items_to_play_queue(&items, true),
            VLC_SUCCESS
        );
        assert_eq!(controller.play_queue().len(), 2);
        assert_eq!(controller.immediate_play_index(), Some(0));

        controller.handle_playback_state_changed(VlcLibraryPlaybackState::Playing);
        assert!(controller.is_background_paused());
        controller.handle_playback_state_changed(VlcLibraryPlaybackState::Paused);
        assert!(!controller.is_background_paused());
    }

    #[test]
    fn folder_management_and_input_item_reload_deduplication() {
        let mut controller = VlcLibraryController::default();
        assert_eq!(controller.add_folder_with_file_url(None), VLC_EINVAL);
        assert_eq!(
            controller.add_folder_with_file_url(Some("file:///Users/vlc/Music")),
            VLC_SUCCESS
        );
        assert_eq!(
            controller.add_folder_with_file_url(Some("file:///Users/vlc/Videos")),
            VLC_SUCCESS
        );
        assert_eq!(
            controller.ban_folder_with_file_url(Some("file:///Users/vlc/Videos")),
            VLC_SUCCESS
        );
        assert!(controller.library_model().unwrap().monitored_folders[1].is_banned);
        assert_eq!(
            controller.unban_folder_with_file_url(Some("file:///Users/vlc/Videos")),
            VLC_SUCCESS
        );
        assert!(!controller.library_model().unwrap().monitored_folders[1].is_banned);

        let input_items = vec![
            VlcInputItem::new(
                "file:///Users/vlc/Music/a.flac",
                "/Users/vlc/Music/a.flac",
                "A",
            ),
            VlcInputItem::new(
                "file:///Users/vlc/Music/b.flac",
                "/Users/vlc/Music/b.flac",
                "B",
            ),
        ];
        controller.reload_media_library_folders_for_input_items(&input_items);
        assert_eq!(
            controller.reloaded_folder_urls(),
            ["file:///Users/vlc/Music".to_string()].as_slice()
        );

        assert_eq!(
            controller.remove_folder_with_file_url(Some("file:///Users/vlc/Videos")),
            VLC_SUCCESS
        );
        assert_eq!(
            controller
                .library_model()
                .unwrap()
                .monitored_folders
                .len(),
            1
        );
    }

    #[test]
    fn playlist_dialogs_and_sorting_criteria_discriminants() {
        let mut controller = VlcLibraryController::default();
        let items = vec![
            VlcPlayQueueItem::from_media_item(VlcMediaLibraryMediaItem::new(42, "Song")),
            VlcPlayQueueItem::unbacked("Stream", Some("https://example.org/stream".into())),
        ];
        controller.set_play_queue(items);

        // Empty/whitespace name is rejected.
        controller.enqueue_dialog_response(Some("   \n ".into()));
        controller.show_create_playlist_dialog_for_play_queue();
        assert!(controller.playlists().is_empty());

        // Valid name creates playlist containing only backed media-library items.
        controller.enqueue_dialog_response(Some("  Road Trip \n".into()));
        controller.show_create_playlist_dialog_for_play_queue();
        assert_eq!(controller.playlists().len(), 1);
        let created = controller.playlists().values().next().unwrap().clone();
        assert_eq!(created.name, "Road Trip");
        assert_eq!(created.media_ids, vec![42]);

        // Same name (modulo whitespace) is ignored on rename; different name succeeds.
        controller.enqueue_dialog_response(Some("Road Trip ".into()));
        controller.show_rename_playlist_dialog_for_playlist(&created);
        assert_eq!(controller.playlists()[&created.library_id].name, "Road Trip");

        controller.enqueue_dialog_response(Some("Night Drive".into()));
        controller.show_rename_playlist_dialog_for_playlist(&created);
        assert_eq!(
            controller.playlists()[&created.library_id].name,
            "Night Drive"
        );

        // Read-only playlists ignore rename requests without emitting dialog prompts.
        let ro = VlcMediaLibraryPlaylist::new(99, "Smart", true);
        controller.show_rename_playlist_dialog_for_playlist(&ro);
        assert!(controller.pending_dialog_requests().is_empty());

        assert_eq!(
            VlcMlSortingCriteria::try_from(13).unwrap(),
            VlcMlSortingCriteria::TrackNumberAlbumReleaseYear
        );
        assert!(VlcMlSortingCriteria::try_from(999).is_err());
    }
}
