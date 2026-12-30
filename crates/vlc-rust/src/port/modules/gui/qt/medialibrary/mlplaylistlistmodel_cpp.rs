//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylistlistmodel.cpp`
//! (and its paired class interface in `modules/gui/qt/medialibrary/mlplaylistlistmodel.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later), compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later
//!   workspace provenance.

use std::collections::{BTreeMap, HashMap};

use crate::prelude::*;

/// Multiply by 3 to cover most DPI settings (16 / 10 aspect ratio).
pub const MLPLAYLISTMODEL_COVER_WIDTH: i32 = 260 * 3;
/// Multiply by 3 to cover most DPI settings (16 / 10 aspect ratio).
pub const MLPLAYLISTMODEL_COVER_HEIGHT: i32 = 162 * 3;

/// Horizontal tile count used when building custom playlist cover URLs.
pub const PLAYLIST_COVERX: i32 = 2;
/// Vertical tile count used when building custom playlist cover URLs.
pub const PLAYLIST_COVERY: i32 = 2;

/// Qt `Qt::DisplayRole` numeric value.
pub const QT_DISPLAY_ROLE: i32 = 0;
/// Qt `Qt::UserRole` numeric base value.
pub const QT_USER_ROLE: i32 = 0x0100;
/// Invalid `MLItemId` numeric identifier (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// 2D integer size mirroring Qt `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Qt orientation enum used by `header_data`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtOrientation {
    Horizontal,
    Vertical,
}

/// Media library parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlParentType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
}

/// Media library playlist type filter (`enum vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlcMlPlaylistType {
    #[default]
    All = 0,
    Audio = 1,
    Video = 2,
    AudioOnly = 3,
    VideoOnly = 4,
}

/// QML-exposed playlist type filter (`MLPlaylistListModel::PlaylistType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PlaylistType {
    #[default]
    All = 0,
    Audio = 1,
    Video = 2,
    AudioOnly = 3,
    VideoOnly = 4,
}

/// Converts QML `PlaylistType` to `VlcMlPlaylistType` (`qmlToMLPlaylistType`).
pub const fn qml_to_ml_playlist_type(playlist_type: PlaylistType) -> VlcMlPlaylistType {
    match playlist_type {
        PlaylistType::All => VlcMlPlaylistType::All,
        PlaylistType::Audio => VlcMlPlaylistType::Audio,
        PlaylistType::Video => VlcMlPlaylistType::Video,
        PlaylistType::AudioOnly => VlcMlPlaylistType::AudioOnly,
        PlaylistType::VideoOnly => VlcMlPlaylistType::VideoOnly,
    }
}

/// Model item roles (`MLPlaylistListModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Roles {
    PlaylistId = QT_USER_ROLE + 1,
    PlaylistName = QT_USER_ROLE + 2,
    PlaylistThumbnail = QT_USER_ROLE + 3,
    PlaylistDuration = QT_USER_ROLE + 4,
    PlaylistCount = QT_USER_ROLE + 5,
    PlaylistNbAudio = QT_USER_ROLE + 6,
    PlaylistNbVideo = QT_USER_ROLE + 7,
    PlaylistNbUnknown = QT_USER_ROLE + 8,
}

impl Roles {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            x if x == Self::PlaylistId as i32 => Some(Self::PlaylistId),
            x if x == Self::PlaylistName as i32 => Some(Self::PlaylistName),
            x if x == Self::PlaylistThumbnail as i32 => Some(Self::PlaylistThumbnail),
            x if x == Self::PlaylistDuration as i32 => Some(Self::PlaylistDuration),
            x if x == Self::PlaylistCount as i32 => Some(Self::PlaylistCount),
            x if x == Self::PlaylistNbAudio as i32 => Some(Self::PlaylistNbAudio),
            x if x == Self::PlaylistNbVideo as i32 => Some(Self::PlaylistNbVideo),
            x if x == Self::PlaylistNbUnknown as i32 => Some(Self::PlaylistNbUnknown),
            _ => None,
        }
    }

    pub const fn role_name(self) -> &'static str {
        match self {
            Self::PlaylistId => "id",
            Self::PlaylistName => "name",
            Self::PlaylistThumbnail => "thumbnail",
            Self::PlaylistDuration => "duration",
            Self::PlaylistCount => "count",
            Self::PlaylistNbAudio => "nb_audio",
            Self::PlaylistNbVideo => "nb_video",
            Self::PlaylistNbUnknown => "nb_unknown",
        }
    }
}

/// Unique media library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub item_type: VlcMlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, item_type: VlcMlParentType) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, VlcMlParentType::Unknown)
    }
}

/// Query parameters for media library queries (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: u32,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl VlcMlQueryParams {
    /// Equivalent to `vlc_ml_query_params_create()`.
    pub fn create() -> Self {
        Self::default()
    }
}

/// Media entry returned by medialibrary queries (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub mrl: String,
    pub title: String,
}

/// Playlist entry returned by medialibrary queries (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: String,
    pub mrl: String,
    pub artwork_mrl: String,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub duration_ms: i64,
}

/// Owned playlist view-model item (`MLPlaylist`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLPlaylist {
    id: MLItemId,
    name: String,
    duration_ms: i64,
    count: u32,
    nb_audio: u32,
    nb_video: u32,
    nb_unknown: u32,
}

impl MLPlaylist {
    /// Constructs an `MLPlaylist` from `vlc_ml_playlist_t`.
    pub fn from_ml_playlist(data: &VlcMlPlaylist) -> Self {
        Self {
            id: MLItemId::new(data.id, VlcMlParentType::Playlist),
            name: data.name.clone(),
            duration_ms: data.duration_ms,
            count: data.nb_media,
            nb_audio: data.nb_audio,
            nb_video: data.nb_video,
            nb_unknown: data.nb_unknown,
        }
    }

    pub fn get_id(&self) -> MLItemId {
        self.id
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    pub fn get_duration_ms(&self) -> i64 {
        self.duration_ms
    }

    /// Equivalent to `VLCDuration::fromMS(m_duration)` mapped to `VlcTick`.
    pub fn get_duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration_ms)
    }

    pub fn get_count(&self) -> u32 {
        self.count
    }

    pub fn get_nb_audio(&self) -> u32 {
        self.nb_audio
    }

    pub fn get_nb_video(&self) -> u32 {
        self.nb_video
    }

    pub fn get_nb_unknown(&self) -> u32 {
        self.nb_unknown
    }
}

/// Variant item passed to `create`, `append`, and `delete_playlists` (`QVariant`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistVariant {
    ItemId(MLItemId),
    MediaUri(String),
    Other,
}

/// Typed role return value mirroring `QVariant`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RoleValue {
    Empty,
    String(String),
    ItemId(MLItemId),
    Duration(VlcTick),
    Count(u32),
}

/// Row index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModelIndex {
    pub row: i32,
}

impl ModelIndex {
    pub const fn new(row: i32) -> Self {
        Self { row }
    }
}

/// Media library event (`MLEvent` / `vlc_ml_event_t` subset handled by `MLPlaylistListModel`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MLEvent {
    PlaylistAdded { entity_id: i64 },
    PlaylistUpdated { entity_id: i64 },
    PlaylistDeleted { entity_id: i64 },
    Other { event_type: i32 },
}

/// Signals and cache operations emitted by `MLPlaylistListModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    CoverSizeChanged,
    CoverDefaultChanged,
    CoverPrefixChanged,
    PlaylistTypeChanged,
    TransactionPendingChanged(bool),
    ResetRequested,
    ResetCache,
    DataChanged {
        first_row: usize,
        last_row: usize,
        roles: Vec<Roles>,
    },
    DeleteItemInCache(MLItemId),
    UpdateItemInCache(MLItemId),
    BaseOnVlcMlEvent(MLEvent),
}

/// Abstraction over `vlc_medialibrary_t` C API calls used by `mlplaylistlistmodel.cpp`.
pub trait MediaLibraryBackend {
    fn playlist_create(&mut self, name: &str) -> Option<VlcMlPlaylist>;
    fn playlist_delete(&mut self, playlist_id: i64) -> bool;
    fn playlist_rename(&mut self, playlist_id: i64, name: &str) -> bool;
    fn playlist_append(&mut self, playlist_id: i64, media_ids: &[i64]) -> bool;
    fn list_media_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Vec<VlcMlMedia>;
    fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia>;
    fn new_external_media(&mut self, mrl: &str) -> Option<VlcMlMedia>;
    fn count_playlists(&self, query: &VlcMlQueryParams, playlist_type: VlcMlPlaylistType) -> usize;
    fn list_playlists(
        &self,
        query: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<VlcMlPlaylist>;
    fn get_playlist(&self, playlist_id: i64) -> Option<VlcMlPlaylist>;
}

/// Abstraction over `DialogsProvider::getTextDialog` for playlist renaming.
pub trait RenameDialogProvider {
    fn get_text_dialog(
        &mut self,
        title: &str,
        label: &str,
        current_text: &str,
    ) -> Option<String>;
}

/// Appends media or parent-collection items into `playlist_id` (`appendMediaIntoPlaylist`).
pub fn append_media_into_playlist(
    ml: &mut dyn MediaLibraryBackend,
    playlist_id: i64,
    item_list: &[MLItemId],
) {
    let query = VlcMlQueryParams::create();

    for &item_id in item_list {
        // When we have a parent it's a collection of media(s).
        if item_id.item_type != VlcMlParentType::Unknown {
            let list = ml.list_media_of(&query, item_id.item_type, item_id.id);
            for media in list {
                let _ = ml.playlist_append(playlist_id, &[media.id]);
            }
        } else {
            // Otherwise we add the media directly.
            let _ = ml.playlist_append(playlist_id, &[item_id.id]);
        }
    }
}

/// Cache loader corresponding to `MLPlaylistListModel::Loader`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Loader {
    pub playlist_type: PlaylistType,
}

impl Loader {
    pub const fn new(playlist_type: PlaylistType) -> Self {
        Self { playlist_type }
    }

    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        let ml_playlist_type = qml_to_ml_playlist_type(self.playlist_type);
        ml.count_playlists(query_params, ml_playlist_type)
    }

    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MLPlaylist> {
        let ml_playlist_type = qml_to_ml_playlist_type(self.playlist_type);
        ml.list_playlists(query_params, ml_playlist_type)
            .iter()
            .map(MLPlaylist::from_ml_playlist)
            .collect()
    }

    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLPlaylist>> {
        if item_id.item_type != VlcMlParentType::Playlist {
            return Err(VlcError::InvalidArg(
                "load_item_by_id requires VlcMlParentType::Playlist".to_string(),
            ));
        }
        Ok(ml
            .get_playlist(item_id.id)
            .as_ref()
            .map(MLPlaylist::from_ml_playlist))
    }
}

/// Pure-Rust port of `MLPlaylistListModel`.
#[derive(Debug, Clone)]
pub struct MLPlaylistListModel {
    cover_size: Size,
    cover_default: String,
    cover_prefix: String,
    playlist_type: PlaylistType,
    transaction_pending: bool,
    reset_after_transaction: bool,
    items: Vec<MLPlaylist>,
    signals: Vec<ModelSignal>,
}

impl Default for MLPlaylistListModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MLPlaylistListModel {
    /// Constructs a new `MLPlaylistListModel` with default 3x DPI cover dimensions.
    pub fn new() -> Self {
        Self {
            cover_size: Size::new(MLPLAYLISTMODEL_COVER_WIDTH, MLPLAYLISTMODEL_COVER_HEIGHT),
            cover_default: String::new(),
            cover_prefix: String::new(),
            playlist_type: PlaylistType::All,
            transaction_pending: false,
            reset_after_transaction: false,
            items: Vec::new(),
            signals: Vec::new(),
        }
    }

    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    pub fn items(&self) -> &[MLPlaylist] {
        &self.items
    }

    pub fn set_items(&mut self, items: Vec<MLPlaylist>) {
        self.items = items;
    }

    pub fn drain_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Creates a new playlist and optionally appends `initial_items` (`create`).
    pub fn create(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        name: &str,
        initial_items: &[PlaylistVariant],
    ) -> VlcResult<Option<MLItemId>> {
        self.set_transaction_pending(true);

        let created_playlist_id = ml
            .playlist_create(name)
            .map(|pl| MLItemId::new(pl.id, VlcMlParentType::Unknown))
            .unwrap_or_default();

        // Intentionally called here and not after `append()` so `append()` can acquire its own transaction.
        self.end_transaction();

        if created_playlist_id.id != 0 {
            self.append(ml, created_playlist_id, initial_items)?;
            Ok(Some(created_playlist_id))
        } else {
            Ok(None)
        }
    }

    /// Appends media items or URIs to an existing playlist (`append`).
    pub fn append(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        playlist_id: MLItemId,
        ids: &[PlaylistVariant],
    ) -> VlcResult<()> {
        if ids.is_empty() {
            return Err(VlcError::InvalidArg("ids must not be empty".to_string()));
        }

        if !self.set_transaction_pending(true) {
            return Ok(());
        }

        let res = match &ids[0] {
            PlaylistVariant::ItemId(_) => {
                let mut ml_item_id_vector = Vec::with_capacity(ids.len());
                for id in ids {
                    match id {
                        PlaylistVariant::ItemId(item_id) => ml_item_id_vector.push(*item_id),
                        _ => {
                            self.end_transaction();
                            return Err(VlcError::InvalidArg(
                                "cannot mix ItemId and non-ItemId variants in append".to_string(),
                            ));
                        }
                    }
                }
                append_media_into_playlist(ml, playlist_id.id, &ml_item_id_vector);
                Ok(())
            }
            PlaylistVariant::MediaUri(_) => {
                for id in ids {
                    let uri = match id {
                        PlaylistVariant::MediaUri(uri) => uri.as_str(),
                        _ => {
                            self.end_transaction();
                            return Err(VlcError::InvalidArg(
                                "cannot mix MediaUri and non-MediaUri variants in append"
                                    .to_string(),
                            ));
                        }
                    };

                    let media = match ml.get_media_by_mrl(uri) {
                        Some(m) => Some(m),
                        None => ml.new_external_media(uri),
                    };

                    if let Some(m) = media {
                        let _ = ml.playlist_append(playlist_id.id, &[m.id]);
                    }
                }
                Ok(())
            }
            PlaylistVariant::Other => Err(VlcError::InvalidArg(
                "unsupported variant type in append".to_string(),
            )),
        };

        self.end_transaction();
        res
    }

    /// Deletes the given playlists (`deletePlaylists`).
    pub fn delete_playlists(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        ids: &[PlaylistVariant],
    ) -> bool {
        if !self.set_transaction_pending(true) {
            return false;
        }

        let mut item_list = Vec::new();
        for id in ids {
            if let PlaylistVariant::ItemId(item_id) = id {
                if item_id.id != 0 {
                    item_list.push(*item_id);
                }
            }
        }

        for item_id in item_list {
            let _ = ml.playlist_delete(item_id.id);
        }

        self.end_transaction();
        true
    }

    /// Prompts for a new playlist name and applies the rename immediately (`showDialogRename`).
    pub fn show_dialog_rename(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        dialog_provider: &mut dyn RenameDialogProvider,
        index: ModelIndex,
    ) -> bool {
        let row = index.row;
        if row < 0 || (row as usize) >= self.row_count() {
            return false;
        }
        let row_idx = row as usize;

        let current_name = self.items[row_idx].get_name().to_string();
        let Some(result) = dialog_provider.get_text_dialog(
            "Rename playlist",
            "Please enter the new playlist name:",
            &current_name,
        ) else {
            return false;
        };

        if result.is_empty() || result == current_name {
            return false;
        }

        let id = self.items[row_idx].get_id().id;
        let _ = ml.playlist_rename(id, &result);

        // We want the change to be visible right away.
        self.items[row_idx].set_name(result);
        self.signals.push(ModelSignal::DataChanged {
            first_row: row_idx,
            last_row: row_idx,
            roles: vec![Roles::PlaylistName],
        });

        true
    }

    /// Returns the `MLItemId` at `index`, or an invalid `MLItemId` if out of bounds (`getItemId`).
    pub fn get_item_id(&self, index: i32) -> MLItemId {
        if index < 0 || (index as usize) >= self.row_count() {
            return MLItemId::default();
        }
        self.items[index as usize].get_id()
    }

    /// Maps role integer values to QML role names (`roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let roles = [
            Roles::PlaylistId,
            Roles::PlaylistName,
            Roles::PlaylistThumbnail,
            Roles::PlaylistDuration,
            Roles::PlaylistCount,
            Roles::PlaylistNbAudio,
            Roles::PlaylistNbVideo,
            Roles::PlaylistNbUnknown,
        ];
        roles
            .into_iter()
            .map(|r| (r.as_i32(), r.role_name()))
            .collect()
    }

    /// Returns role data for a specific playlist item (`itemRoleData`).
    pub fn item_role_data(&self, playlist: Option<&MLPlaylist>, role: i32) -> RoleValue {
        let Some(playlist) = playlist else {
            return RoleValue::Empty;
        };

        if role == QT_DISPLAY_ROLE {
            return RoleValue::String(playlist.get_name().to_string());
        }

        match Roles::from_i32(role) {
            Some(Roles::PlaylistId) => RoleValue::ItemId(playlist.get_id()),
            Some(Roles::PlaylistName) => RoleValue::String(playlist.get_name().to_string()),
            Some(Roles::PlaylistThumbnail) => RoleValue::String(self.get_cover(playlist)),
            Some(Roles::PlaylistDuration) => RoleValue::Duration(playlist.get_duration_tick()),
            Some(Roles::PlaylistCount) => RoleValue::Count(playlist.get_count()),
            Some(Roles::PlaylistNbAudio) => RoleValue::Count(playlist.get_nb_audio()),
            Some(Roles::PlaylistNbVideo) => RoleValue::Count(playlist.get_nb_video()),
            Some(Roles::PlaylistNbUnknown) => RoleValue::Count(playlist.get_nb_unknown()),
            None => RoleValue::Empty,
        }
    }

    /// Returns table header data (`headerData`).
    pub fn header_data(
        &self,
        section: i32,
        orientation: QtOrientation,
        role: i32,
    ) -> RoleValue {
        if role != QT_DISPLAY_ROLE || orientation == QtOrientation::Vertical {
            return RoleValue::Empty;
        }
        if section == 0 {
            RoleValue::String("Name".to_string())
        } else {
            RoleValue::Empty
        }
    }

    /// Creates the `Loader` configured with this model's `playlist_type` (`createMLLoader`).
    pub fn create_ml_loader(&self) -> Loader {
        Loader::new(self.playlist_type)
    }

    /// Builds the custom cover URL for `playlist` (`getCover` / `MLCustomCover::url`).
    pub fn get_cover(&self, playlist: &MLPlaylist) -> String {
        let id = playlist.get_id();
        format!(
            "image://mlcustomcover/?id={}&type={}&width={}&height={}&countX={}&countY={}&blur=0&split=0&default_cover={}",
            id.id,
            id.item_type as i32,
            self.cover_size.width,
            self.cover_size.height,
            PLAYLIST_COVERX,
            PLAYLIST_COVERY,
            self.cover_default
        )
    }

    fn end_transaction(&mut self) {
        self.set_transaction_pending(false);
    }

    fn set_transaction_pending(&mut self, value: bool) -> bool {
        if self.transaction_pending == value {
            return false;
        }

        self.transaction_pending = value;

        if !value && self.reset_after_transaction {
            self.reset_after_transaction = false;
            self.signals.push(ModelSignal::ResetRequested);
        }

        self.signals
            .push(ModelSignal::TransactionPendingChanged(value));
        true
    }

    /// Handles a media library event (`onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: MLEvent) {
        let is_playlist_event = matches!(
            event,
            MLEvent::PlaylistUpdated { .. }
                | MLEvent::PlaylistDeleted { .. }
                | MLEvent::PlaylistAdded { .. }
        );

        if self.transaction_pending && is_playlist_event {
            self.reset_after_transaction = true;
            return;
        }

        match event {
            MLEvent::PlaylistDeleted { entity_id } => {
                let item_id = MLItemId::new(entity_id, VlcMlParentType::Playlist);
                self.signals.push(ModelSignal::DeleteItemInCache(item_id));
                return;
            }
            MLEvent::PlaylistUpdated { entity_id } => {
                let item_id = MLItemId::new(entity_id, VlcMlParentType::Playlist);
                self.signals.push(ModelSignal::UpdateItemInCache(item_id));
                return;
            }
            MLEvent::PlaylistAdded { .. } => {
                self.signals.push(ModelSignal::ResetRequested);
            }
            MLEvent::Other { .. } => {}
        }

        self.signals.push(ModelSignal::BaseOnVlcMlEvent(event));
    }

    pub fn transaction_pending(&self) -> bool {
        self.transaction_pending
    }

    pub fn reset_after_transaction(&self) -> bool {
        self.reset_after_transaction
    }

    pub fn cover_size(&self) -> Size {
        self.cover_size
    }

    pub fn set_cover_size(&mut self, size: Size) {
        if self.cover_size == size {
            return;
        }
        self.cover_size = size;
        self.signals.push(ModelSignal::CoverSizeChanged);
    }

    pub fn cover_default(&self) -> &str {
        &self.cover_default
    }

    pub fn set_cover_default(&mut self, file_name: impl Into<String>) {
        let file_name = file_name.into();
        if self.cover_default == file_name {
            return;
        }
        self.cover_default = file_name;
        self.signals.push(ModelSignal::CoverDefaultChanged);
    }

    pub fn cover_prefix(&self) -> &str {
        &self.cover_prefix
    }

    pub fn set_cover_prefix(&mut self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if self.cover_prefix == prefix {
            return;
        }
        self.cover_prefix = prefix;
        self.signals.push(ModelSignal::CoverPrefixChanged);
    }

    pub fn playlist_type(&self) -> PlaylistType {
        self.playlist_type
    }

    pub fn set_playlist_type(&mut self, playlist_type: PlaylistType) {
        if self.playlist_type == playlist_type {
            return;
        }
        self.playlist_type = playlist_type;
        self.signals.push(ModelSignal::ResetCache);
        self.signals.push(ModelSignal::PlaylistTypeChanged);
    }
}

/// Deterministic in-memory medialibrary store supporting `MediaLibraryBackend`.
#[derive(Debug, Default)]
pub struct InMemoryMediaLibrary {
    next_playlist_id: i64,
    next_media_id: i64,
    pub playlists: BTreeMap<i64, VlcMlPlaylist>,
    pub playlist_items: BTreeMap<i64, Vec<i64>>,
    pub media_by_id: BTreeMap<i64, VlcMlMedia>,
    pub collections: BTreeMap<(i32, i64), Vec<i64>>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self {
            next_playlist_id: 1,
            next_media_id: 1,
            playlists: BTreeMap::new(),
            playlist_items: BTreeMap::new(),
            media_by_id: BTreeMap::new(),
            collections: BTreeMap::new(),
        }
    }

    pub fn insert_media(&mut self, mrl: impl Into<String>, title: impl Into<String>) -> VlcMlMedia {
        let id = self.next_media_id;
        self.next_media_id += 1;
        let media = VlcMlMedia {
            id,
            mrl: mrl.into(),
            title: title.into(),
        };
        self.media_by_id.insert(id, media.clone());
        media
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn playlist_create(&mut self, name: &str) -> Option<VlcMlPlaylist> {
        let id = self.next_playlist_id;
        self.next_playlist_id += 1;
        let pl = VlcMlPlaylist {
            id,
            name: name.to_string(),
            mrl: format!("ml://playlist/{id}"),
            artwork_mrl: String::new(),
            nb_media: 0,
            nb_video: 0,
            nb_audio: 0,
            nb_unknown: 0,
            duration_ms: 0,
        };
        self.playlists.insert(id, pl.clone());
        self.playlist_items.insert(id, Vec::new());
        Some(pl)
    }

    fn playlist_delete(&mut self, playlist_id: i64) -> bool {
        self.playlist_items.remove(&playlist_id);
        self.playlists.remove(&playlist_id).is_some()
    }

    fn playlist_rename(&mut self, playlist_id: i64, name: &str) -> bool {
        if let Some(pl) = self.playlists.get_mut(&playlist_id) {
            pl.name = name.to_string();
            true
        } else {
            false
        }
    }

    fn playlist_append(&mut self, playlist_id: i64, media_ids: &[i64]) -> bool {
        let Some(pl) = self.playlists.get_mut(&playlist_id) else {
            return false;
        };
        let items = self.playlist_items.entry(playlist_id).or_default();
        items.extend_from_slice(media_ids);
        pl.nb_media = items.len() as u32;
        true
    }

    fn list_media_of(
        &self,
        _query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Vec<VlcMlMedia> {
        let Some(ids) = self.collections.get(&(parent_type as i32, parent_id)) else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|id| self.media_by_id.get(id).cloned())
            .collect()
    }

    fn get_media_by_mrl(&self, mrl: &str) -> Option<VlcMlMedia> {
        self.media_by_id.values().find(|m| m.mrl == mrl).cloned()
    }

    fn new_external_media(&mut self, mrl: &str) -> Option<VlcMlMedia> {
        Some(self.insert_media(mrl, mrl))
    }

    fn count_playlists(
        &self,
        query: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> usize {
        self.list_playlists(query, playlist_type).len()
    }

    fn list_playlists(
        &self,
        query: &VlcMlQueryParams,
        playlist_type: VlcMlPlaylistType,
    ) -> Vec<VlcMlPlaylist> {
        let mut out: Vec<VlcMlPlaylist> = self
            .playlists
            .values()
            .filter(|pl| match playlist_type {
                VlcMlPlaylistType::All => true,
                VlcMlPlaylistType::Audio => pl.nb_audio > 0,
                VlcMlPlaylistType::Video => pl.nb_video > 0,
                VlcMlPlaylistType::AudioOnly => pl.nb_audio > 0 && pl.nb_video == 0 && pl.nb_unknown == 0,
                VlcMlPlaylistType::VideoOnly => pl.nb_video > 0 && pl.nb_audio == 0 && pl.nb_unknown == 0,
            })
            .filter(|pl| match &query.pattern {
                Some(pat) if !pat.is_empty() => pl.name.contains(pat.as_str()),
                _ => true,
            })
            .cloned()
            .collect();

        if query.offset as usize >= out.len() {
            return Vec::new();
        }
        out.drain(..query.offset as usize);
        if query.nb_results > 0 && out.len() > query.nb_results as usize {
            out.truncate(query.nb_results as usize);
        }
        out
    }

    fn get_playlist(&self, playlist_id: i64) -> Option<VlcMlPlaylist> {
        self.playlists.get(&playlist_id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubDialog {
        response: Option<String>,
    }

    impl RenameDialogProvider for StubDialog {
        fn get_text_dialog(
            &mut self,
            _title: &str,
            _label: &str,
            _current_text: &str,
        ) -> Option<String> {
            self.response.clone()
        }
    }

    #[test]
    fn test_constants_and_role_mappings() {
        assert_eq!(MLPLAYLISTMODEL_COVER_WIDTH, 780);
        assert_eq!(MLPLAYLISTMODEL_COVER_HEIGHT, 486);
        assert_eq!(PLAYLIST_COVERX, 2);
        assert_eq!(PLAYLIST_COVERY, 2);

        let model = MLPlaylistListModel::new();
        assert_eq!(model.cover_size(), Size::new(780, 486));
        assert_eq!(model.playlist_type(), PlaylistType::All);

        let roles = model.role_names();
        assert_eq!(roles.len(), 8);
        assert_eq!(roles.get(&(QT_USER_ROLE + 1)), Some(&"id"));
        assert_eq!(roles.get(&(QT_USER_ROLE + 2)), Some(&"name"));
        assert_eq!(roles.get(&(QT_USER_ROLE + 8)), Some(&"nb_unknown"));

        assert_eq!(
            model.header_data(0, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            RoleValue::String("Name".to_string())
        );
        assert_eq!(
            model.header_data(0, QtOrientation::Vertical, QT_DISPLAY_ROLE),
            RoleValue::Empty
        );
        assert_eq!(
            model.header_data(1, QtOrientation::Horizontal, QT_DISPLAY_ROLE),
            RoleValue::Empty
        );
    }

    #[test]
    fn test_create_append_and_delete_playlists() {
        let mut ml = InMemoryMediaLibrary::new();
        let m1 = ml.insert_media("file:///track1.flac", "Track 1");
        ml.collections
            .insert((VlcMlParentType::Album as i32, 42), vec![m1.id]);

        let mut model = MLPlaylistListModel::new();
        let created = model
            .create(
                &mut ml,
                "Roadtrip",
                &[
                    PlaylistVariant::ItemId(MLItemId::new(42, VlcMlParentType::Album)),
                    PlaylistVariant::ItemId(MLItemId::new(99, VlcMlParentType::Unknown)),
                ],
            )
            .expect("create should succeed")
            .expect("playlist id should be returned");

        assert_eq!(ml.playlist_items.get(&created.id), Some(&vec![m1.id, 99]));
        assert!(!model.transaction_pending());

        // Appending by URI should reuse existing media and create missing external media.
        model
            .append(
                &mut ml,
                created,
                &[
                    PlaylistVariant::MediaUri("file:///track1.flac".to_string()),
                    PlaylistVariant::MediaUri("file:///new_ext.mp3".to_string()),
                ],
            )
            .expect("append by URI should succeed");

        let appended = ml.playlist_items.get(&created.id).unwrap();
        assert_eq!(appended.len(), 4);
        assert_eq!(appended[2], m1.id);

        // Delete skips invalid / zero IDs and removes valid playlist IDs.
        assert!(model.delete_playlists(
            &mut ml,
            &[
                PlaylistVariant::Other,
                PlaylistVariant::ItemId(MLItemId::new(0, VlcMlParentType::Playlist)),
                PlaylistVariant::ItemId(created),
            ],
        ));
        assert!(!ml.playlists.contains_key(&created.id));
    }

    #[test]
    fn test_transaction_event_coalescing_and_ml_events() {
        let mut model = MLPlaylistListModel::new();

        // Outside transaction: delete/update target cache, add emits ResetRequested + base event.
        model.on_vlc_ml_event(MLEvent::PlaylistDeleted { entity_id: 7 });
        model.on_vlc_ml_event(MLEvent::PlaylistUpdated { entity_id: 8 });
        model.on_vlc_ml_event(MLEvent::PlaylistAdded { entity_id: 9 });

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![
                ModelSignal::DeleteItemInCache(MLItemId::new(7, VlcMlParentType::Playlist)),
                ModelSignal::UpdateItemInCache(MLItemId::new(8, VlcMlParentType::Playlist)),
                ModelSignal::ResetRequested,
                ModelSignal::BaseOnVlcMlEvent(MLEvent::PlaylistAdded { entity_id: 9 }),
            ]
        );

        // During transaction: playlist events defer into a single ResetRequested upon completion.
        assert!(model.set_transaction_pending(true));
        model.on_vlc_ml_event(MLEvent::PlaylistUpdated { entity_id: 10 });
        assert!(model.reset_after_transaction());
        model.end_transaction();
        assert!(!model.reset_after_transaction());

        let tx_signals = model.drain_signals();
        assert_eq!(
            tx_signals,
            vec![
                ModelSignal::TransactionPendingChanged(true),
                ModelSignal::ResetRequested,
                ModelSignal::TransactionPendingChanged(false),
            ]
        );
    }

    #[test]
    fn test_rename_role_data_and_loader() {
        let mut ml = InMemoryMediaLibrary::new();
        let pl = ml.playlist_create("Initial").unwrap();
        let mut item = MLPlaylist::from_ml_playlist(&pl);
        item.set_name("Initial");

        let mut model = MLPlaylistListModel::new();
        model.set_items(vec![item]);
        model.set_cover_default("qrc:///default.svg");
        let _ = model.drain_signals();

        let mut dlg = StubDialog {
            response: Some("Renamed".to_string()),
        };
        assert!(model.show_dialog_rename(&mut ml, &mut dlg, ModelIndex::new(0)));
        assert_eq!(ml.get_playlist(pl.id).unwrap().name, "Renamed");
        assert_eq!(
            model.item_role_data(Some(&model.items()[0]), Roles::PlaylistName.as_i32()),
            RoleValue::String("Renamed".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&model.items()[0]), Roles::PlaylistDuration.as_i32()),
            RoleValue::Duration(vlc_tick_from_ms(0))
        );

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![ModelSignal::DataChanged {
                first_row: 0,
                last_row: 0,
                roles: vec![Roles::PlaylistName],
            }]
        );

        let loader = model.create_ml_loader();
        let query = VlcMlQueryParams::create();
        assert_eq!(loader.count(&ml, &query), 1);
        assert_eq!(loader.load(&ml, &query)[0].get_name(), "Renamed");
        assert!(loader
            .load_item_by_id(&ml, MLItemId::new(pl.id, VlcMlParentType::Album))
            .is_err());
        assert_eq!(
            loader
                .load_item_by_id(&ml, MLItemId::new(pl.id, VlcMlParentType::Playlist))
                .unwrap()
                .unwrap()
                .get_name(),
            "Renamed"
        );
    }
}
