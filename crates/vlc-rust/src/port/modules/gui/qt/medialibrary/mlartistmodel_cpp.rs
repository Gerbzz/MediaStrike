//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlartistmodel.cpp`
//! (with declarations from `modules/gui/qt/medialibrary/mlartistmodel.hpp`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/medialibrary/mlartistmodel.cpp` — Copyright (C) 2019 VLC authors and VideoLAN
//!   Licensed under GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//! - `include/vlc_media_library.h` — Copyright (C) 2008-2010 the VideoLAN Team and AUTHORS
//!   Licensed under GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Base Qt `Qt::UserRole` constant (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Sentinel ID for an invalid/unassigned `MlItemId` (`INVALID_MLITEMID_ID = 0`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Model roles exposed by `MLArtistModel::Roles`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ArtistRole {
    Id = QT_USER_ROLE + 1,
    Name = QT_USER_ROLE + 2,
    ShortBio = QT_USER_ROLE + 3,
    Cover = QT_USER_ROLE + 4,
    NbAlbums = QT_USER_ROLE + 5,
    NbTracks = QT_USER_ROLE + 6,
}

impl ArtistRole {
    /// Convert a raw Qt role integer to `ArtistRole`.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::Id as i32 => Some(Self::Id),
            x if x == Self::Name as i32 => Some(Self::Name),
            x if x == Self::ShortBio as i32 => Some(Self::ShortBio),
            x if x == Self::Cover as i32 => Some(Self::Cover),
            x if x == Self::NbAlbums as i32 => Some(Self::NbAlbums),
            x if x == Self::NbTracks as i32 => Some(Self::NbTracks),
            _ => None,
        }
    }

    /// Return the QML role name associated with this role in `MLArtistModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::Id => "id",
            Self::Name => "name",
            Self::ShortBio => "short_bio",
            Self::Cover => "cover",
            Self::NbAlbums => "nb_albums",
            Self::NbTracks => "nb_tracks",
        }
    }
}

/// Parent entity kind (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Show,
    Genre,
    Group,
    Folder,
    Playlist,
}

impl fmt::Display for VlcMlParentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        };
        f.write_str(label)
    }
}

/// Medialibrary item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MlItemId {
    pub id: i64,
    pub item_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            item_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    pub const fn new(id: i64, item_type: VlcMlParentType) -> Self {
        Self { id, item_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.item_type, VlcMlParentType::Unknown)
    }
}

impl fmt::Display for MlItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.item_type, self.id)
    }
}

/// Sorting criteria (`enum vlc_ml_sorting_criteria_t`).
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
    PlayCount,
    Album,
    FileName,
    TrackNumber,
    Rating,
    TrackNumberAlbumReleaseYear,
}

/// Medialibrary query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Medialibrary thumbnail entry (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Raw medialibrary artist record (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: String,
    pub short_bio: String,
    pub thumbnail_small: VlcMlThumbnail,
    pub thumbnail_banner: VlcMlThumbnail,
    pub mb_id: String,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Qt/QML artist item (`MLArtist` subclassing `MLItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlArtist {
    id: MlItemId,
    name: String,
    short_bio: String,
    cover: String,
    nb_albums: u32,
    nb_tracks: u32,
}

impl MlArtist {
    /// Construct an `MlArtist` from a `vlc_ml_artist_t` record (`MLArtist::MLArtist`).
    pub fn from_vlc_artist(data: &VlcMlArtist) -> Self {
        Self {
            id: MlItemId::new(data.id, VlcMlParentType::Artist),
            name: data.name.clone(),
            short_bio: data.short_bio.clone(),
            cover: data.thumbnail_small.mrl.clone(),
            nb_albums: data.nb_album,
            nb_tracks: data.nb_tracks,
        }
    }

    /// Direct constructor for tests or callers with pre-resolved fields.
    pub fn new(
        id: i64,
        name: impl Into<String>,
        short_bio: impl Into<String>,
        cover: impl Into<String>,
        nb_albums: u32,
        nb_tracks: u32,
    ) -> Self {
        Self {
            id: MlItemId::new(id, VlcMlParentType::Artist),
            name: name.into(),
            short_bio: short_bio.into(),
            cover: cover.into(),
            nb_albums,
            nb_tracks,
        }
    }

    pub const fn id(&self) -> MlItemId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn short_bio(&self) -> &str {
        &self.short_bio
    }

    pub fn cover(&self) -> &str {
        &self.cover
    }

    pub const fn nb_albums(&self) -> u32 {
        self.nb_albums
    }

    pub const fn nb_tracks(&self) -> u32 {
        self.nb_tracks
    }

    /// Project artist fields into a `VlcMeta` metadata map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("id", self.id.to_string());
        meta.set("name", self.name.as_str());
        meta.set("short_bio", self.short_bio.as_str());
        meta.set("cover", self.cover.as_str());
        meta.set("nb_albums", self.nb_albums.to_string());
        meta.set("nb_tracks", self.nb_tracks.to_string());
        meta
    }
}

/// Typed role value returned by `MLArtistModel::itemRoleData` (analogous to `QVariant`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ArtistRoleValue {
    None,
    Id(MlItemId),
    Text(String),
    Count(u32),
}

impl ArtistRoleValue {
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::None)
    }

    /// Convert to `crate::prelude::VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::None => VlcValue::Void,
            Self::Id(item_id) => VlcValue::Int(item_id.id),
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::Count(n) => VlcValue::Int(i64::from(*n)),
        }
    }
}

/// Medialibrary event types (`enum vlc_ml_event_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    ArtistAdded,
    ArtistUpdated,
    ArtistDeleted,
    AlbumAdded,
    AlbumUpdated,
    AlbumDeleted,
    GroupAdded,
    GroupUpdated,
    GroupDeleted,
    PlaylistAdded,
    PlaylistUpdated,
    PlaylistDeleted,
    GenreAdded,
    GenreUpdated,
    GenreDeleted,
    BookmarksAdded,
    BookmarksUpdated,
    BookmarksDeleted,
    FolderAdded,
    FolderUpdated,
    FolderDeleted,
    Other(i32),
}

/// Owned medialibrary event (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlEvent {
    pub event_type: VlcMlEventType,
    pub entity_id: i64,
}

impl MlEvent {
    pub const fn new(event_type: VlcMlEventType, entity_id: i64) -> Self {
        Self {
            event_type,
            entity_id,
        }
    }
}

/// Action triggered by `MLArtistModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlModelAction {
    ResetRequested,
    UpdateItemInCache(MlItemId),
    DeleteItemInCache(MlItemId),
    Ignored,
    ForwardToBase,
}

/// Backend interface abstracting `vlc_medialibrary_t` artist queries.
pub trait MediaLibraryBackend {
    fn count_artists(&self, query_params: &VlcMlQueryParams, include_all: bool) -> usize;
    fn count_artists_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize;
    fn list_artists(
        &self,
        query_params: &VlcMlQueryParams,
        include_all: bool,
    ) -> Option<Vec<VlcMlArtist>>;
    fn list_artists_of(
        &self,
        query_params: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Option<Vec<VlcMlArtist>>;
    fn get_artist(&self, id: i64) -> Option<VlcMlArtist>;
}

/// Loader operations for `MLArtistModel` (`MLArtistModel::Loader`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlArtistLoader {
    pub parent: MlItemId,
}

impl MlArtistLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    /// Port of `MLArtistModel::Loader::count`.
    pub fn count<B: MediaLibraryBackend + ?Sized>(
        &self,
        ml: &B,
        query_params: &VlcMlQueryParams,
    ) -> usize {
        if self.parent.id <= 0 {
            ml.count_artists(query_params, false)
        } else {
            ml.count_artists_of(query_params, self.parent.item_type, self.parent.id)
        }
    }

    /// Port of `MLArtistModel::Loader::load`.
    pub fn load<B: MediaLibraryBackend + ?Sized>(
        &self,
        ml: &B,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MlArtist> {
        let artist_list = if self.parent.id <= 0 {
            ml.list_artists(query_params, false)
        } else {
            ml.list_artists_of(query_params, self.parent.item_type, self.parent.id)
        };

        let Some(artists) = artist_list else {
            return Vec::new();
        };

        artists.iter().map(MlArtist::from_vlc_artist).collect()
    }

    /// Port of `MLArtistModel::Loader::loadItemById`.
    ///
    /// Panics if `item_id.item_type != VlcMlParentType::Artist`, matching the
    /// upstream `assert(itemId.type == VLC_ML_PARENT_ARTIST)`.
    pub fn load_item_by_id<B: MediaLibraryBackend + ?Sized>(
        &self,
        ml: &B,
        item_id: MlItemId,
    ) -> Option<MlArtist> {
        assert_eq!(
            item_id.item_type,
            VlcMlParentType::Artist,
            "load_item_by_id requires VlcMlParentType::Artist"
        );
        ml.get_artist(item_id.id).as_ref().map(MlArtist::from_vlc_artist)
    }

    /// Fallible variant of `load_item_by_id` returning `VlcError::InvalidArg`
    /// when `item_id.item_type` is not `VlcMlParentType::Artist`.
    pub fn try_load_item_by_id<B: MediaLibraryBackend + ?Sized>(
        &self,
        ml: &B,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlArtist>> {
        if item_id.item_type != VlcMlParentType::Artist {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_ARTIST, got {}",
                item_id.item_type
            )));
        }
        Ok(ml
            .get_artist(item_id.id)
            .as_ref()
            .map(MlArtist::from_vlc_artist))
    }
}

/// Qt medialibrary artist list model (`MLArtistModel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlArtistModel {
    parent: MlItemId,
    favorite_only: bool,
    reset_requested_count: usize,
    pending_updates: Vec<MlItemId>,
    pending_deletes: Vec<MlItemId>,
    forwarded_events: Vec<VlcMlEventType>,
}

impl MlArtistModel {
    /// Port of `MLArtistModel::MLArtistModel`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct a model scoped to a parent entity (e.g. a genre).
    pub fn with_parent(parent: MlItemId) -> Self {
        Self {
            parent,
            ..Self::default()
        }
    }

    pub const fn parent_id(&self) -> MlItemId {
        self.parent
    }

    pub fn set_parent_id(&mut self, parent: MlItemId) {
        self.parent = parent;
    }

    pub fn unset_parent_id(&mut self) {
        self.parent = MlItemId::default();
    }

    pub const fn favorite_only(&self) -> bool {
        self.favorite_only
    }

    pub fn set_favorite_only(&mut self, favorite_only: bool) {
        self.favorite_only = favorite_only;
    }

    pub const fn reset_requested_count(&self) -> usize {
        self.reset_requested_count
    }

    pub fn pending_updates(&self) -> &[MlItemId] {
        &self.pending_updates
    }

    pub fn pending_deletes(&self) -> &[MlItemId] {
        &self.pending_deletes
    }

    pub fn forwarded_events(&self) -> &[VlcMlEventType] {
        &self.forwarded_events
    }

    /// Port of `MLArtistModel::itemRoleData`.
    pub fn item_role_data(&self, item: &MlArtist, role: i32) -> ArtistRoleValue {
        match ArtistRole::from_i32(role) {
            Some(ArtistRole::Id) => ArtistRoleValue::Id(item.id()),
            Some(ArtistRole::Name) => ArtistRoleValue::Text(item.name().to_owned()),
            Some(ArtistRole::ShortBio) => ArtistRoleValue::Text(item.short_bio().to_owned()),
            Some(ArtistRole::Cover) => ArtistRoleValue::Text(item.cover().to_owned()),
            Some(ArtistRole::NbAlbums) => ArtistRoleValue::Count(item.nb_albums()),
            Some(ArtistRole::NbTracks) => ArtistRoleValue::Count(item.nb_tracks()),
            None => ArtistRoleValue::None,
        }
    }

    /// Port of `MLArtistModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        HashMap::from([
            (ArtistRole::Id as i32, ArtistRole::Id.role_name()),
            (ArtistRole::Name as i32, ArtistRole::Name.role_name()),
            (ArtistRole::ShortBio as i32, ArtistRole::ShortBio.role_name()),
            (ArtistRole::Cover as i32, ArtistRole::Cover.role_name()),
            (ArtistRole::NbAlbums as i32, ArtistRole::NbAlbums.role_name()),
            (ArtistRole::NbTracks as i32, ArtistRole::NbTracks.role_name()),
        ])
    }

    /// Port of `MLArtistModel::nameToCriteria`.
    pub fn name_to_criteria(&self, name: &[u8]) -> VlcMlSortingCriteria {
        match name {
            b"name" => VlcMlSortingCriteria::Alpha,
            b"nb_tracks" => VlcMlSortingCriteria::TrackNumber,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Port of `MLArtistModel::onVlcMlEvent`.
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlModelAction {
        match event.event_type {
            VlcMlEventType::ArtistAdded => {
                self.reset_requested_count += 1;
                MlModelAction::ResetRequested
            }
            VlcMlEventType::ArtistUpdated => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Unknown);
                self.pending_updates.push(item_id);
                MlModelAction::UpdateItemInCache(item_id)
            }
            VlcMlEventType::ArtistDeleted => {
                let item_id = MlItemId::new(event.entity_id, VlcMlParentType::Unknown);
                self.pending_deletes.push(item_id);
                MlModelAction::DeleteItemInCache(item_id)
            }
            VlcMlEventType::GenreDeleted => {
                if self.parent.id != 0
                    && self.parent.item_type == VlcMlParentType::Genre
                    && self.parent.id == event.entity_id
                {
                    self.reset_requested_count += 1;
                    MlModelAction::ResetRequested
                } else {
                    MlModelAction::Ignored
                }
            }
            other => {
                self.forwarded_events.push(other);
                MlModelAction::ForwardToBase
            }
        }
    }

    /// Port of `MLArtistModel::createMLLoader`.
    pub const fn create_ml_loader(&self) -> MlArtistLoader {
        MlArtistLoader::new(self.parent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLibrary {
        global_artists: Vec<VlcMlArtist>,
        by_parent: HashMap<(VlcMlParentType, i64), Vec<VlcMlArtist>>,
        return_none_on_list: bool,
    }

    impl MockMediaLibrary {
        fn sample_artist(id: i64, name: &str, nb_album: u32, nb_tracks: u32) -> VlcMlArtist {
            VlcMlArtist {
                id,
                name: name.to_owned(),
                short_bio: format!("Bio of {name}"),
                thumbnail_small: VlcMlThumbnail {
                    mrl: format!("file:///covers/{id}.jpg"),
                    status: VlcMlThumbnailStatus::Available,
                },
                nb_album,
                nb_tracks,
                ..Default::default()
            }
        }
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn count_artists(&self, _query_params: &VlcMlQueryParams, include_all: bool) -> usize {
            assert!(!include_all);
            self.global_artists.len()
        }

        fn count_artists_of(
            &self,
            _query_params: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> usize {
            self.by_parent
                .get(&(parent_type, parent_id))
                .map_or(0, Vec::len)
        }

        fn list_artists(
            &self,
            _query_params: &VlcMlQueryParams,
            include_all: bool,
        ) -> Option<Vec<VlcMlArtist>> {
            assert!(!include_all);
            if self.return_none_on_list {
                None
            } else {
                Some(self.global_artists.clone())
            }
        }

        fn list_artists_of(
            &self,
            _query_params: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> Option<Vec<VlcMlArtist>> {
            if self.return_none_on_list {
                return None;
            }
            self.by_parent.get(&(parent_type, parent_id)).cloned()
        }

        fn get_artist(&self, id: i64) -> Option<VlcMlArtist> {
            self.global_artists
                .iter()
                .chain(self.by_parent.values().flatten())
                .find(|a| a.id == id)
                .cloned()
        }
    }

    #[test]
    fn role_names_and_item_role_data_match_upstream() {
        let model = MlArtistModel::new();
        let roles = model.role_names();
        assert_eq!(roles.len(), 6);
        assert_eq!(roles.get(&(ArtistRole::Id as i32)), Some(&"id"));
        assert_eq!(roles.get(&(ArtistRole::Name as i32)), Some(&"name"));
        assert_eq!(roles.get(&(ArtistRole::ShortBio as i32)), Some(&"short_bio"));
        assert_eq!(roles.get(&(ArtistRole::Cover as i32)), Some(&"cover"));
        assert_eq!(roles.get(&(ArtistRole::NbAlbums as i32)), Some(&"nb_albums"));
        assert_eq!(roles.get(&(ArtistRole::NbTracks as i32)), Some(&"nb_tracks"));

        let artist = MlArtist::new(42, "Miles Davis", "Jazz trumpeter", "file:///miles.png", 12, 85);
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::Id as i32),
            ArtistRoleValue::Id(MlItemId::new(42, VlcMlParentType::Artist))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::Name as i32),
            ArtistRoleValue::Text("Miles Davis".to_owned())
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ShortBio as i32),
            ArtistRoleValue::Text("Jazz trumpeter".to_owned())
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::Cover as i32),
            ArtistRoleValue::Text("file:///miles.png".to_owned())
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::NbAlbums as i32),
            ArtistRoleValue::Count(12)
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::NbTracks as i32),
            ArtistRoleValue::Count(85)
        );
        assert_eq!(model.item_role_data(&artist, 9999), ArtistRoleValue::None);
    }

    #[test]
    fn name_to_criteria_maps_expected_columns() {
        let model = MlArtistModel::new();
        assert_eq!(model.name_to_criteria(b"name"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria(b"nb_tracks"),
            VlcMlSortingCriteria::TrackNumber
        );
        assert_eq!(
            model.name_to_criteria(b"nb_albums"),
            VlcMlSortingCriteria::Default
        );
        assert_eq!(model.name_to_criteria(b""), VlcMlSortingCriteria::Default);
    }

    #[test]
    fn on_vlc_ml_event_handles_artist_and_genre_events() {
        let mut model = MlArtistModel::with_parent(MlItemId::new(7, VlcMlParentType::Genre));

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::ArtistAdded, 10)),
            MlModelAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::ArtistUpdated, 11)),
            MlModelAction::UpdateItemInCache(MlItemId::new(11, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::ArtistDeleted, 12)),
            MlModelAction::DeleteItemInCache(MlItemId::new(12, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::GenreDeleted, 99)),
            MlModelAction::Ignored
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::GenreDeleted, 7)),
            MlModelAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::new(VlcMlEventType::AlbumUpdated, 5)),
            MlModelAction::ForwardToBase
        );
        assert_eq!(model.reset_requested_count(), 2);
        assert_eq!(model.forwarded_events(), &[VlcMlEventType::AlbumUpdated]);
    }

    #[test]
    fn loader_routes_global_and_parented_queries_and_loads_by_id() {
        let a1 = MockMediaLibrary::sample_artist(1, "Bach", 10, 120);
        let a2 = MockMediaLibrary::sample_artist(2, "Coltrane", 8, 64);
        let ml = MockMediaLibrary {
            global_artists: vec![a1.clone(), a2.clone()],
            by_parent: HashMap::from([(
                (VlcMlParentType::Genre, 5),
                vec![a2],
            )]),
            return_none_on_list: false,
        };
        let params = VlcMlQueryParams::default();

        let global_loader = MlArtistModel::new().create_ml_loader();
        assert_eq!(global_loader.count(&ml, &params), 2);
        let loaded_global = global_loader.load(&ml, &params);
        assert_eq!(loaded_global.len(), 2);
        assert_eq!(loaded_global[0].name(), "Bach");

        let genre_loader =
            MlArtistModel::with_parent(MlItemId::new(5, VlcMlParentType::Genre)).create_ml_loader();
        assert_eq!(genre_loader.count(&ml, &params), 1);
        let loaded_genre = genre_loader.load(&ml, &params);
        assert_eq!(loaded_genre.len(), 1);
        assert_eq!(loaded_genre[0].name(), "Coltrane");

        let fetched = global_loader
            .load_item_by_id(&ml, MlItemId::new(1, VlcMlParentType::Artist))
            .expect("artist 1 should exist");
        assert_eq!(fetched.name(), "Bach");
        assert_eq!(fetched.cover(), "file:///covers/1.jpg");
        assert!(global_loader
            .load_item_by_id(&ml, MlItemId::new(999, VlcMlParentType::Artist))
            .is_none());
        assert!(global_loader
            .try_load_item_by_id(&ml, MlItemId::new(1, VlcMlParentType::Album))
            .is_err());
    }
}
