//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/medialibrary/mlplaylistlistmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlplaylistlistmodel.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (ported into the `vlc-rust` LGPL-2.1-or-later crate)
//!
//! This module provides the pure-Rust data model interface, role definitions,
//! playlist filter types, transaction/event state machine, and media-library
//! loader contract corresponding to `MLPlaylistListModel` and `MLPlaylistListModel::Loader`.

use std::collections::HashMap;

use crate::prelude::*;

/// Equivalent of `Qt::DisplayRole` (`0`).
pub const QT_DISPLAY_ROLE: i32 = 0;

/// Equivalent of `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Default cover dimensions used by `MLPlaylistListModel` (16:10 scaled by 3x DPI).
pub const MLPLAYLISTMODEL_COVER_WIDTH: i32 = 260 * 3;
pub const MLPLAYLISTMODEL_COVER_HEIGHT: i32 = 162 * 3;

/// Grid counts used when composing playlist mosaic covers.
pub const PLAYLIST_COVER_X: i32 = 2;
pub const PLAYLIST_COVER_Y: i32 = 2;

/// Item roles exposed by `MLPlaylistListModel` (`MLPlaylistListModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// Convert a raw Qt role integer into a `Roles` variant if it matches.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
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

    /// Return the integer role identifier.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Return the QML role name associated with this role.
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

/// Playlist content filter (`MLPlaylistListModel::PlaylistType`).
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

/// 2D integer size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    /// Construct a new `Size`.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Return `true` when either dimension is non-positive.
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

impl Default for Size {
    fn default() -> Self {
        Self::new(MLPLAYLISTMODEL_COVER_WIDTH, MLPLAYLISTMODEL_COVER_HEIGHT)
    }
}

/// Layout orientation mirroring `Qt::Orientation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Orientation {
    #[default]
    Horizontal,
    Vertical,
}

/// Model index mirroring `QModelIndex`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ModelIndex {
    pub row: i32,
    pub column: i32,
    pub valid: bool,
}

impl ModelIndex {
    /// Create a valid model index at `(row, column)`.
    pub const fn new(row: i32, column: i32) -> Self {
        Self {
            row,
            column,
            valid: row >= 0 && column >= 0,
        }
    }

    /// Create an invalid model index.
    pub const fn invalid() -> Self {
        Self {
            row: -1,
            column: -1,
            valid: false,
        }
    }
}

/// MediaLibrary parent entity kind (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ParentType {
    #[default]
    Unknown,
    Playlist,
    Album,
    Artist,
    Genre,
    Other(i32),
}

/// Identifier of a MediaLibrary item (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ItemId {
    pub id: i64,
    pub parent_type: ParentType,
}

impl ItemId {
    /// Construct an `ItemId` with explicit numeric ID and parent type.
    pub const fn new(id: i64, parent_type: ParentType) -> Self {
        Self { id, parent_type }
    }

    /// Return `true` if the identifier refers to a valid non-zero entity.
    pub const fn is_valid(self) -> bool {
        self.id > 0
    }
}

/// Query parameters passed to the media library (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QueryParams {
    pub search_pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: i32,
    pub desc: bool,
}

/// Playlist entry representation (`MLPlaylist` / `MLItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaylistItem {
    pub id: ItemId,
    pub name: String,
    pub thumbnail: String,
    pub duration: VlcTick,
    pub count: u32,
    pub nb_audio: u32,
    pub nb_video: u32,
    pub nb_unknown: u32,
}

impl Default for PlaylistItem {
    fn default() -> Self {
        Self {
            id: ItemId::default(),
            name: String::new(),
            thumbnail: String::new(),
            duration: VLC_TICK_INVALID,
            count: 0,
            nb_audio: 0,
            nb_video: 0,
            nb_unknown: 0,
        }
    }
}

/// Input entry accepted by `MLPlaylistListModel::create` and `append` (`QVariantList`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaylistInputItem {
    MlItem(ItemId),
    MediaUri(String),
}

/// Typed value returned by `item_role_data` and `header_data` (`QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum ModelValue {
    Null,
    Bool(bool),
    Int(i64),
    Uint(u32),
    Tick(VlcTick),
    Text(String),
    ItemId(ItemId),
}

impl From<ModelValue> for VlcValue {
    fn from(value: ModelValue) -> Self {
        match value {
            ModelValue::Null => VlcValue::Void,
            ModelValue::Bool(b) => VlcValue::Bool(b),
            ModelValue::Int(i) => VlcValue::Int(i),
            ModelValue::Uint(u) => VlcValue::Int(i64::from(u)),
            ModelValue::Tick(t) => VlcValue::Int(t),
            ModelValue::Text(s) => VlcValue::String(s),
            ModelValue::ItemId(id) => VlcValue::Int(id.id),
        }
    }
}

/// MediaLibrary events handled by `MLPlaylistListModel::onVlcMlEvent` (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEvent {
    PlaylistAdded { entity_id: i64 },
    PlaylistUpdated { entity_id: i64 },
    PlaylistDeleted { entity_id: i64 },
    Other(i32),
}

/// Qt signals emitted by `MLPlaylistListModel`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ModelSignal {
    CoverSizeChanged,
    CoverDefaultChanged,
    CoverPrefixChanged,
    PlaylistTypeChanged,
    TransactionPendingChanged(bool),
    ResetRequested,
    CacheReset,
    DeleteItemInCache(ItemId),
    UpdateItemInCache(ItemId),
    DataChanged { row: usize, roles: Vec<Roles> },
}

/// Abstract backend interface representing `vlc_medialibrary_t` operations
/// required by `MLPlaylistListModel::Loader` and model mutations.
pub trait MediaLibraryBackend {
    fn count_playlists(&self, query_params: &QueryParams, playlist_type: PlaylistType) -> usize;

    fn list_playlists(
        &self,
        query_params: &QueryParams,
        playlist_type: PlaylistType,
    ) -> Vec<PlaylistItem>;

    fn get_playlist(&self, id: i64) -> Option<PlaylistItem>;

    fn create_playlist(&mut self, name: &str) -> VlcResult<ItemId>;

    fn append_to_playlist(&mut self, playlist_id: i64, items: &[PlaylistInputItem])
        -> VlcResult<()>;

    fn delete_playlist(&mut self, playlist_id: i64) -> VlcResult<()>;

    fn rename_playlist(&mut self, playlist_id: i64, new_name: &str) -> VlcResult<()>;
}

/// Loader operations interface (`MLListCacheLoader::MLOp`).
pub trait PlaylistLoaderOp {
    fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &QueryParams) -> usize;

    fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &QueryParams) -> Vec<PlaylistItem>;

    fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: ItemId,
    ) -> VlcResult<Option<PlaylistItem>>;
}

/// Concrete cache loader for `MLPlaylistListModel` (`MLPlaylistListModel::Loader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Loader {
    pub playlist_type: PlaylistType,
}

impl Loader {
    /// Construct a new `Loader` bound to the given `PlaylistType`.
    pub const fn new(playlist_type: PlaylistType) -> Self {
        Self { playlist_type }
    }
}

impl PlaylistLoaderOp for Loader {
    fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &QueryParams) -> usize {
        ml.count_playlists(query_params, self.playlist_type)
    }

    fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &QueryParams) -> Vec<PlaylistItem> {
        ml.list_playlists(query_params, self.playlist_type)
    }

    fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: ItemId,
    ) -> VlcResult<Option<PlaylistItem>> {
        if item_id.parent_type != ParentType::Playlist {
            return Err(VlcError::InvalidArg(
                "load_item_by_id requires ParentType::Playlist".to_owned(),
            ));
        }
        Ok(ml.get_playlist(item_id.id))
    }
}

/// Pure-Rust representation of `MLPlaylistListModel`.
#[derive(Debug, Clone)]
pub struct MLPlaylistListModel {
    cover_size: Size,
    cover_default: String,
    cover_prefix: String,
    playlist_type: PlaylistType,
    transaction_pending: bool,
    reset_after_transaction: bool,
    items: Vec<PlaylistItem>,
    signals: Vec<ModelSignal>,
}

impl Default for MLPlaylistListModel {
    fn default() -> Self {
        Self::new()
    }
}

impl MLPlaylistListModel {
    /// Construct a new `MLPlaylistListModel` (`MLPlaylistListModel::MLPlaylistListModel`).
    pub fn new() -> Self {
        Self {
            cover_size: Size::default(),
            cover_default: String::new(),
            cover_prefix: String::new(),
            playlist_type: PlaylistType::All,
            transaction_pending: false,
            reset_after_transaction: false,
            items: Vec::new(),
            signals: Vec::new(),
        }
    }

    /// Replace the cached playlist items (e.g. after a `Loader::load` pass).
    pub fn set_items(&mut self, items: Vec<PlaylistItem>) {
        self.items = items;
    }

    /// Read-only view of cached playlist items.
    pub fn items(&self) -> &[PlaylistItem] {
        &self.items
    }

    /// Number of rows currently in the model (`rowCount`).
    pub fn row_count(&self) -> usize {
        self.items.len()
    }

    /// Drain emitted signals in chronological order.
    pub fn drain_signals(&mut self) -> Vec<ModelSignal> {
        std::mem::take(&mut self.signals)
    }

    /// Create a playlist and optionally append `initial_items`
    /// (`MLPlaylistListModel::create`).
    pub fn create(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        name: &str,
        initial_items: &[PlaylistInputItem],
    ) -> VlcResult<ItemId> {
        if !self.set_transaction_pending(true) {
            return Err(VlcError::Generic("transaction already pending".to_owned()));
        }

        let created = ml.create_playlist(name);
        self.end_transaction();

        let playlist_id = created?;
        if playlist_id.is_valid() && !initial_items.is_empty() {
            self.append(ml, playlist_id, initial_items)?;
        }
        Ok(playlist_id)
    }

    /// Append items or media URIs to an existing playlist (`MLPlaylistListModel::append`).
    pub fn append(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        playlist_id: ItemId,
        ids: &[PlaylistInputItem],
    ) -> VlcResult<()> {
        if ids.is_empty() {
            return Err(VlcError::InvalidArg("ids must not be empty".to_owned()));
        }
        if !self.set_transaction_pending(true) {
            return Ok(());
        }

        let res = ml.append_to_playlist(playlist_id.id, ids);
        self.end_transaction();
        res
    }

    /// Delete one or more playlists (`MLPlaylistListModel::deletePlaylists`).
    pub fn delete_playlists(&mut self, ml: &mut dyn MediaLibraryBackend, ids: &[ItemId]) -> bool {
        if !self.set_transaction_pending(true) {
            return false;
        }

        for item_id in ids {
            if item_id.id != 0 {
                let _ = ml.delete_playlist(item_id.id);
            }
        }

        self.end_transaction();
        true
    }

    /// Rename the playlist at `index` using a caller-supplied dialog result
    /// (`MLPlaylistListModel::showDialogRename`).
    pub fn show_dialog_rename(
        &mut self,
        ml: &mut dyn MediaLibraryBackend,
        index: ModelIndex,
        new_name: Option<&str>,
    ) -> bool {
        if !index.valid || index.row < 0 {
            return false;
        }
        let row = index.row as usize;
        let Some(current) = self.items.get(row) else {
            return false;
        };

        let Some(result) = new_name else {
            return false;
        };
        if result.is_empty() || result == current.name {
            return false;
        }

        let id = current.id.id;
        if ml.rename_playlist(id, result).is_err() {
            return false;
        }

        if let Some(playlist) = self.items.get_mut(row) {
            playlist.name = result.to_owned();
        }
        self.signals.push(ModelSignal::DataChanged {
            row,
            roles: vec![Roles::PlaylistName],
        });
        true
    }

    /// Return the `ItemId` at `index`, or an invalid default `ItemId` if out of bounds
    /// (`MLPlaylistListModel::getItemId`).
    pub fn get_item_id(&self, index: i32) -> ItemId {
        if index < 0 {
            return ItemId::default();
        }
        self.items
            .get(index as usize)
            .map(|item| item.id)
            .unwrap_or_default()
    }

    /// Return whether a media-library write transaction is pending
    /// (`MLPlaylistListModel::transactionPending`).
    pub const fn transaction_pending(&self) -> bool {
        self.transaction_pending
    }

    /// Return the QML role name map (`MLPlaylistListModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        [
            Roles::PlaylistId,
            Roles::PlaylistName,
            Roles::PlaylistThumbnail,
            Roles::PlaylistDuration,
            Roles::PlaylistCount,
            Roles::PlaylistNbAudio,
            Roles::PlaylistNbVideo,
            Roles::PlaylistNbUnknown,
        ]
        .into_iter()
        .map(|r| (r.as_i32(), r.role_name()))
        .collect()
    }

    /// Return header metadata (`MLPlaylistListModel::headerData`).
    pub fn header_data(&self, section: i32, orientation: Orientation, role: i32) -> ModelValue {
        if role != QT_DISPLAY_ROLE || orientation == Orientation::Vertical {
            return ModelValue::Null;
        }
        if section == 0 {
            ModelValue::Text("Name".to_owned())
        } else {
            ModelValue::Null
        }
    }

    /// Extract role data for a playlist item (`MLPlaylistListModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&PlaylistItem>, role: i32) -> ModelValue {
        let Some(playlist) = item else {
            return ModelValue::Null;
        };

        if role == QT_DISPLAY_ROLE {
            return ModelValue::Text(playlist.name.clone());
        }

        match Roles::from_i32(role) {
            Some(Roles::PlaylistId) => ModelValue::ItemId(playlist.id),
            Some(Roles::PlaylistName) => ModelValue::Text(playlist.name.clone()),
            Some(Roles::PlaylistThumbnail) => ModelValue::Text(self.get_cover(playlist)),
            Some(Roles::PlaylistDuration) => ModelValue::Tick(playlist.duration),
            Some(Roles::PlaylistCount) => ModelValue::Uint(playlist.count),
            Some(Roles::PlaylistNbAudio) => ModelValue::Uint(playlist.nb_audio),
            Some(Roles::PlaylistNbVideo) => ModelValue::Uint(playlist.nb_video),
            Some(Roles::PlaylistNbUnknown) => ModelValue::Uint(playlist.nb_unknown),
            None => ModelValue::Null,
        }
    }

    /// Create the loader configured with the current `playlistType`
    /// (`MLPlaylistListModel::createMLLoader`).
    pub fn create_ml_loader(&self) -> Loader {
        Loader::new(self.playlist_type)
    }

    /// Build the cover URL/descriptor for `playlist` (`MLPlaylistListModel::getCover`).
    pub fn get_cover(&self, playlist: &PlaylistItem) -> String {
        if !playlist.thumbnail.is_empty() {
            if self.cover_prefix.is_empty() {
                return playlist.thumbnail.clone();
            }
            return format!("{}{}", self.cover_prefix, playlist.thumbnail);
        }

        format!(
            "{}playlist/{}/{}x{}/{}x{}?default={}",
            self.cover_prefix,
            playlist.id.id,
            self.cover_size.width,
            self.cover_size.height,
            PLAYLIST_COVER_X,
            PLAYLIST_COVER_Y,
            self.cover_default
        )
    }

    /// End the active transaction (`MLPlaylistListModel::endTransaction`).
    fn end_transaction(&mut self) {
        self.set_transaction_pending(false);
    }

    /// Update transaction state and flush deferred resets (`MLPlaylistListModel::setTransactionPending`).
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

    /// Handle incoming VLC MediaLibrary events (`MLPlaylistListModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: MlEvent) {
        let is_playlist_event = matches!(
            event,
            MlEvent::PlaylistAdded { .. }
                | MlEvent::PlaylistUpdated { .. }
                | MlEvent::PlaylistDeleted { .. }
        );

        if self.transaction_pending && is_playlist_event {
            self.reset_after_transaction = true;
            return;
        }

        match event {
            MlEvent::PlaylistDeleted { entity_id } => {
                let item_id = ItemId::new(entity_id, ParentType::Playlist);
                self.items.retain(|p| p.id != item_id);
                self.signals.push(ModelSignal::DeleteItemInCache(item_id));
            }
            MlEvent::PlaylistUpdated { entity_id } => {
                let item_id = ItemId::new(entity_id, ParentType::Playlist);
                self.signals.push(ModelSignal::UpdateItemInCache(item_id));
            }
            MlEvent::PlaylistAdded { .. } => {
                self.signals.push(ModelSignal::ResetRequested);
            }
            MlEvent::Other(_) => {}
        }
    }

    /// `coverSize` property getter.
    pub const fn cover_size(&self) -> Size {
        self.cover_size
    }

    /// `coverSize` property setter.
    pub fn set_cover_size(&mut self, size: Size) {
        if self.cover_size == size {
            return;
        }
        self.cover_size = size;
        self.signals.push(ModelSignal::CoverSizeChanged);
    }

    /// `coverDefault` property getter.
    pub fn cover_default(&self) -> &str {
        &self.cover_default
    }

    /// `coverDefault` property setter.
    pub fn set_cover_default(&mut self, file_name: impl Into<String>) {
        let file_name = file_name.into();
        if self.cover_default == file_name {
            return;
        }
        self.cover_default = file_name;
        self.signals.push(ModelSignal::CoverDefaultChanged);
    }

    /// `coverPrefix` property getter.
    pub fn cover_prefix(&self) -> &str {
        &self.cover_prefix
    }

    /// `coverPrefix` property setter.
    pub fn set_cover_prefix(&mut self, prefix: impl Into<String>) {
        let prefix = prefix.into();
        if self.cover_prefix == prefix {
            return;
        }
        self.cover_prefix = prefix;
        self.signals.push(ModelSignal::CoverPrefixChanged);
    }

    /// `playlistType` property getter.
    pub const fn playlist_type(&self) -> PlaylistType {
        self.playlist_type
    }

    /// `playlistType` property setter.
    pub fn set_playlist_type(&mut self, playlist_type: PlaylistType) {
        if self.playlist_type == playlist_type {
            return;
        }
        self.playlist_type = playlist_type;
        self.items.clear();
        self.signals.push(ModelSignal::CacheReset);
        self.signals.push(ModelSignal::PlaylistTypeChanged);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMl {
        playlists: Vec<PlaylistItem>,
        next_id: i64,
        appended: Vec<(i64, Vec<PlaylistInputItem>)>,
    }

    impl MockMl {
        fn new() -> Self {
            Self {
                playlists: vec![PlaylistItem {
                    id: ItemId::new(10, ParentType::Playlist),
                    name: "Favorites".to_owned(),
                    thumbnail: String::new(),
                    duration: vlc_tick_from_sec(120),
                    count: 5,
                    nb_audio: 3,
                    nb_video: 2,
                    nb_unknown: 0,
                }],
                next_id: 11,
                appended: Vec::new(),
            }
        }
    }

    impl MediaLibraryBackend for MockMl {
        fn count_playlists(
            &self,
            _query_params: &QueryParams,
            _playlist_type: PlaylistType,
        ) -> usize {
            self.playlists.len()
        }

        fn list_playlists(
            &self,
            _query_params: &QueryParams,
            _playlist_type: PlaylistType,
        ) -> Vec<PlaylistItem> {
            self.playlists.clone()
        }

        fn get_playlist(&self, id: i64) -> Option<PlaylistItem> {
            self.playlists.iter().find(|p| p.id.id == id).cloned()
        }

        fn create_playlist(&mut self, name: &str) -> VlcResult<ItemId> {
            let id = ItemId::new(self.next_id, ParentType::Unknown);
            self.next_id += 1;
            self.playlists.push(PlaylistItem {
                id: ItemId::new(id.id, ParentType::Playlist),
                name: name.to_owned(),
                ..PlaylistItem::default()
            });
            Ok(id)
        }

        fn append_to_playlist(
            &mut self,
            playlist_id: i64,
            items: &[PlaylistInputItem],
        ) -> VlcResult<()> {
            self.appended.push((playlist_id, items.to_vec()));
            Ok(())
        }

        fn delete_playlist(&mut self, playlist_id: i64) -> VlcResult<()> {
            self.playlists.retain(|p| p.id.id != playlist_id);
            Ok(())
        }

        fn rename_playlist(&mut self, playlist_id: i64, new_name: &str) -> VlcResult<()> {
            if let Some(p) = self.playlists.iter_mut().find(|p| p.id.id == playlist_id) {
                p.name = new_name.to_owned();
                Ok(())
            } else {
                Err(VlcError::NotFound(format!("playlist {playlist_id}")))
            }
        }
    }

    #[test]
    fn roles_and_header_data_match_upstream() {
        let model = MLPlaylistListModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 8);
        assert_eq!(names.get(&(QT_USER_ROLE + 1)), Some(&"id"));
        assert_eq!(names.get(&(QT_USER_ROLE + 2)), Some(&"name"));
        assert_eq!(names.get(&(QT_USER_ROLE + 8)), Some(&"nb_unknown"));
        assert_eq!(Roles::from_i32(QT_USER_ROLE + 4), Some(Roles::PlaylistDuration));
        assert_eq!(Roles::from_i32(QT_USER_ROLE + 99), None);

        assert_eq!(
            model.header_data(0, Orientation::Horizontal, QT_DISPLAY_ROLE),
            ModelValue::Text("Name".to_owned())
        );
        assert_eq!(
            model.header_data(1, Orientation::Horizontal, QT_DISPLAY_ROLE),
            ModelValue::Null
        );
        assert_eq!(
            model.header_data(0, Orientation::Vertical, QT_DISPLAY_ROLE),
            ModelValue::Null
        );
    }

    #[test]
    fn item_role_data_and_cover_generation() {
        let mut model = MLPlaylistListModel::new();
        model.set_cover_size(Size::new(320, 200));
        model.set_cover_default("default_cover.svg");
        model.set_cover_prefix("image://ml/");

        let ml = MockMl::new();
        let loader = model.create_ml_loader();
        let items = loader.load(&ml, &QueryParams::default());
        model.set_items(items);

        let item = &model.items()[0];
        assert_eq!(
            model.item_role_data(Some(item), QT_DISPLAY_ROLE),
            ModelValue::Text("Favorites".to_owned())
        );
        assert_eq!(
            model.item_role_data(Some(item), Roles::PlaylistDuration.as_i32()),
            ModelValue::Tick(vlc_tick_from_sec(120))
        );
        assert_eq!(
            model.item_role_data(Some(item), Roles::PlaylistNbAudio.as_i32()),
            ModelValue::Uint(3)
        );
        assert_eq!(
            model.item_role_data(Some(item), Roles::PlaylistThumbnail.as_i32()),
            ModelValue::Text("image://ml/playlist/10/320x200/2x2?default=default_cover.svg".to_owned())
        );
        assert_eq!(model.get_item_id(0), item.id);
        assert_eq!(model.get_item_id(5), ItemId::default());
    }

    #[test]
    fn transaction_defers_ml_events_until_completion() {
        let mut model = MLPlaylistListModel::new();
        assert!(model.set_transaction_pending(true));
        assert!(!model.set_transaction_pending(true));

        model.on_vlc_ml_event(MlEvent::PlaylistUpdated { entity_id: 42 });
        assert!(model.transaction_pending());
        model.end_transaction();

        let signals = model.drain_signals();
        assert_eq!(
            signals,
            vec![
                ModelSignal::TransactionPendingChanged(true),
                ModelSignal::ResetRequested,
                ModelSignal::TransactionPendingChanged(false),
            ]
        );
    }

    #[test]
    fn create_rename_and_loader_by_id() {
        let mut model = MLPlaylistListModel::new();
        let mut ml = MockMl::new();

        let created = model
            .create(
                &mut ml,
                "Roadtrip",
                &[PlaylistInputItem::MediaUri("file:///song.flac".to_owned())],
            )
            .expect("create should succeed");
        assert_eq!(created.id, 11);
        assert_eq!(ml.appended.len(), 1);

        let loader = model.create_ml_loader();
        assert_eq!(loader.count(&ml, &QueryParams::default()), 2);
        let fetched = loader
            .load_item_by_id(&ml, ItemId::new(11, ParentType::Playlist))
            .expect("valid playlist parent");
        assert_eq!(fetched.as_ref().map(|p| p.name.as_str()), Some("Roadtrip"));
        assert!(loader
            .load_item_by_id(&ml, ItemId::new(11, ParentType::Album))
            .is_err());

        model.set_items(loader.load(&ml, &QueryParams::default()));
        assert!(model.show_dialog_rename(&mut ml, ModelIndex::new(1, 0), Some("Chill Mix")));
        assert_eq!(model.items()[1].name, "Chill Mix");
        assert!(!model.show_dialog_rename(&mut ml, ModelIndex::new(1, 0), Some("Chill Mix")));
    }
}
