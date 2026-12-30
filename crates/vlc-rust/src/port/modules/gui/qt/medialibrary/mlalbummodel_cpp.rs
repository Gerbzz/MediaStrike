//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlalbummodel.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlalbummodel.cpp` (with companion declarations
//!   from `mlalbummodel.hpp`, `mlalbum.hpp`, `mlqmltypes.hpp`, `mlhelper.hpp`, and
//!   `include/vlc_media_library.h`).
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC licensing).

use std::collections::HashMap;

use crate::prelude::*;

/// Base numeric offset matching `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Invalid `MlItemId` sentinel (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Sorting criteria for media library queries (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    FileName = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// Parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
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

/// Thumbnail slot indices (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

/// Number of thumbnail slots (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Thumbnail availability status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Thumbnail metadata (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Album record returned by the media library (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist: String,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Generic query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlQueryParams {
    pub pattern: Option<String>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl Default for VlcMlQueryParams {
    fn default() -> Self {
        Self {
            pattern: None,
            nb_results: 0,
            offset: 0,
            sort: VlcMlSortingCriteria::Default,
            desc: false,
            favorite_only: false,
            public_only: false,
        }
    }
}

/// Typed item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MlItemId {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_ML_ITEM_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }
}

/// Media library events relevant to `MlAlbumModel` (`MLEvent` / `vlc_ml_event_type`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEvent {
    AlbumAdded { entity_id: i64 },
    AlbumUpdated { entity_id: i64 },
    AlbumDeleted { entity_id: i64 },
    ArtistDeleted { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    MediaAdded { entity_id: i64 },
    MediaUpdated { entity_id: i64 },
    MediaDeleted { entity_id: i64 },
    Other { event_type: i32 },
}

/// Model item roles (`MLAlbumModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AlbumRole {
    AlbumId = QT_USER_ROLE + 1,
    AlbumTitle = QT_USER_ROLE + 2,
    AlbumReleaseYear = QT_USER_ROLE + 3,
    AlbumShortSummary = QT_USER_ROLE + 4,
    AlbumCover = QT_USER_ROLE + 5,
    AlbumMainArtist = QT_USER_ROLE + 6,
    AlbumNbTracks = QT_USER_ROLE + 7,
    AlbumDuration = QT_USER_ROLE + 8,
    AlbumTitleFirstSymbol = QT_USER_ROLE + 9,
    AlbumMainArtistFirstSymbol = QT_USER_ROLE + 10,
}

impl AlbumRole {
    /// Convert a raw Qt-style integer role into `AlbumRole`.
    pub const fn from_raw(role: i32) -> Option<Self> {
        match role {
            x if x == Self::AlbumId as i32 => Some(Self::AlbumId),
            x if x == Self::AlbumTitle as i32 => Some(Self::AlbumTitle),
            x if x == Self::AlbumReleaseYear as i32 => Some(Self::AlbumReleaseYear),
            x if x == Self::AlbumShortSummary as i32 => Some(Self::AlbumShortSummary),
            x if x == Self::AlbumCover as i32 => Some(Self::AlbumCover),
            x if x == Self::AlbumMainArtist as i32 => Some(Self::AlbumMainArtist),
            x if x == Self::AlbumNbTracks as i32 => Some(Self::AlbumNbTracks),
            x if x == Self::AlbumDuration as i32 => Some(Self::AlbumDuration),
            x if x == Self::AlbumTitleFirstSymbol as i32 => Some(Self::AlbumTitleFirstSymbol),
            x if x == Self::AlbumMainArtistFirstSymbol as i32 => {
                Some(Self::AlbumMainArtistFirstSymbol)
            }
            _ => None,
        }
    }

    /// Return the QML role name string for this role.
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::AlbumId => "id",
            Self::AlbumTitle => "title",
            Self::AlbumReleaseYear => "release_year",
            Self::AlbumShortSummary => "shortsummary",
            Self::AlbumCover => "cover",
            Self::AlbumMainArtist => "main_artist",
            Self::AlbumNbTracks => "nb_tracks",
            Self::AlbumDuration => "duration",
            Self::AlbumTitleFirstSymbol => "title_first_symbol",
            Self::AlbumMainArtistFirstSymbol => "main_artist_first_symbol",
        }
    }
}

/// Duration wrapper matching `VLCDuration::fromMS(m_duration)` with tick conversion.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct AlbumDuration {
    pub ticks: VlcTick,
    pub valid: bool,
}

impl AlbumDuration {
    /// Construct from milliseconds (`VLCDuration::fromMS`).
    pub const fn from_ms(ms: i64) -> Self {
        if ms < 0 {
            Self {
                ticks: VLC_TICK_INVALID,
                valid: false,
            }
        } else {
            Self {
                ticks: vlc_tick_from_ms(ms),
                valid: true,
            }
        }
    }

    pub const fn as_milliseconds(self) -> i64 {
        if self.valid {
            ms_from_vlc_tick(self.ticks)
        } else {
            0
        }
    }
}

/// Album item view model (`MLAlbum`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlAlbum {
    pub item_id: MlItemId,
    pub title: String,
    pub release_year: u32,
    pub short_summary: String,
    pub cover: String,
    pub main_artist: String,
    pub nb_tracks: u32,
    pub duration_ms: i64,
}

impl MlAlbum {
    /// Construct an `MlAlbum` from a raw media-library `VlcMlAlbum` record.
    pub fn from_vlc_ml_album(data: &VlcMlAlbum) -> Self {
        Self {
            item_id: MlItemId::new(data.id, VlcMlParentType::Album),
            title: data.title.clone(),
            release_year: data.year,
            short_summary: data.summary.clone(),
            cover: data.thumbnails[VlcMlThumbnailSize::Small as usize]
                .mrl
                .clone(),
            main_artist: data.artist.clone(),
            nb_tracks: data.nb_tracks,
            duration_ms: data.duration_ms,
        }
    }

    pub const fn id(&self) -> MlItemId {
        self.item_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub const fn release_year(&self) -> u32 {
        self.release_year
    }

    pub fn short_summary(&self) -> &str {
        &self.short_summary
    }

    pub fn cover(&self) -> &str {
        &self.cover
    }

    pub fn artist(&self) -> &str {
        &self.main_artist
    }

    pub const fn nb_tracks(&self) -> u32 {
        self.nb_tracks
    }

    pub const fn duration(&self) -> AlbumDuration {
        AlbumDuration::from_ms(self.duration_ms)
    }
}

/// Value returned by `MlAlbumModel::item_role_data` (`QVariant`).
#[derive(Debug, Clone, PartialEq)]
pub enum AlbumRoleValue {
    Id(MlItemId),
    Text(String),
    UInt(u32),
    Duration(AlbumDuration),
    Empty,
}

impl AlbumRoleValue {
    /// Project into `crate::prelude::VlcValue` when a generic VLC value is needed.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Id(item_id) => VlcValue::Int(item_id.id),
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::UInt(v) => VlcValue::Int(i64::from(*v)),
            Self::Duration(d) => VlcValue::Int(d.ticks),
            Self::Empty => VlcValue::Void,
        }
    }
}

/// Side-effect/cache action emitted when processing media-library events.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ModelCacheAction {
    None,
    ResetRequested,
    DeleteItemInCache(MlItemId),
    UpdateItemInCache(MlItemId),
    ForwardToBaseModel,
}

/// Trait representing the media library backend queries used by `MlAlbumLoader`.
pub trait MediaLibraryAlbumBackend {
    fn count_albums(&self, query: &VlcMlQueryParams) -> VlcResult<usize>;
    fn count_albums_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> VlcResult<usize>;
    fn list_albums(&self, query: &VlcMlQueryParams) -> VlcResult<Vec<VlcMlAlbum>>;
    fn list_albums_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> VlcResult<Vec<VlcMlAlbum>>;
    fn get_album(&self, album_id: i64) -> VlcResult<Option<VlcMlAlbum>>;
}

/// Helper matching `getFirstSymbol` in `mlhelper.cpp`.
pub fn get_first_symbol(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => String::from("#"),
    }
}

/// Loader corresponding to `MLAlbumModel::Loader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlAlbumLoader {
    pub parent: MlItemId,
}

impl MlAlbumLoader {
    pub const fn new(parent: MlItemId) -> Self {
        Self { parent }
    }

    /// Port of `MLAlbumModel::Loader::count`.
    pub fn count<B: MediaLibraryAlbumBackend>(
        &self,
        ml: &B,
        query: &VlcMlQueryParams,
    ) -> VlcResult<usize> {
        if self.parent.id <= 0 {
            ml.count_albums(query)
        } else {
            ml.count_albums_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    /// Port of `MLAlbumModel::Loader::load`.
    pub fn load<B: MediaLibraryAlbumBackend>(
        &self,
        ml: &B,
        query: &VlcMlQueryParams,
    ) -> VlcResult<Vec<MlAlbum>> {
        let album_list = if self.parent.id <= 0 {
            ml.list_albums(query)?
        } else {
            ml.list_albums_of(query, self.parent.parent_type, self.parent.id)?
        };
        Ok(album_list
            .iter()
            .map(MlAlbum::from_vlc_ml_album)
            .collect())
    }

    /// Port of `MLAlbumModel::Loader::loadItemById`.
    pub fn load_item_by_id<B: MediaLibraryAlbumBackend>(
        &self,
        ml: &B,
        item_id: MlItemId,
    ) -> VlcResult<Option<MlAlbum>> {
        if item_id.parent_type != VlcMlParentType::Album {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_ALBUM, got {:?}",
                item_id.parent_type
            )));
        }
        let album = ml.get_album(item_id.id)?;
        Ok(album.as_ref().map(MlAlbum::from_vlc_ml_album))
    }
}

/// Pure-Rust port of `MLAlbumModel`.
#[derive(Debug, Clone, Default)]
pub struct MlAlbumModel {
    pub parent: MlItemId,
    pub cache: Vec<MlAlbum>,
    pub reset_count: u64,
}

impl MlAlbumModel {
    /// Port of `MLAlbumModel::MLAlbumModel`.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_parent(parent: MlItemId) -> Self {
        Self {
            parent,
            cache: Vec::new(),
            reset_count: 0,
        }
    }

    /// Port of `MLAlbumModel::roleNames`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let roles = [
            AlbumRole::AlbumId,
            AlbumRole::AlbumTitle,
            AlbumRole::AlbumReleaseYear,
            AlbumRole::AlbumShortSummary,
            AlbumRole::AlbumCover,
            AlbumRole::AlbumMainArtist,
            AlbumRole::AlbumNbTracks,
            AlbumRole::AlbumDuration,
            AlbumRole::AlbumTitleFirstSymbol,
            AlbumRole::AlbumMainArtistFirstSymbol,
        ];
        roles
            .into_iter()
            .map(|r| (r as i32, r.as_name()))
            .collect()
    }

    /// Port of `MLAlbumModel::nameToCriteria`.
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "id" => VlcMlSortingCriteria::Default,
            "title" => VlcMlSortingCriteria::Alpha,
            "release_year" => VlcMlSortingCriteria::ReleaseDate,
            "main_artist" => VlcMlSortingCriteria::Artist,
            "duration" => VlcMlSortingCriteria::Duration,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Port of `MLAlbumModel::onVlcMlEvent`.
    ///
    /// Mutates model cache / reset counter according to upstream event rules and returns
    /// the resulting `ModelCacheAction` (returning `ForwardToBaseModel` when the event
    /// falls through to `MLBaseModel::onVlcMlEvent`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> ModelCacheAction {
        match *event {
            MlEvent::AlbumAdded { .. } => {
                self.reset_count = self.reset_count.saturating_add(1);
                ModelCacheAction::ResetRequested
            }
            MlEvent::AlbumDeleted { entity_id } => {
                let item_id = MlItemId::new(entity_id, VlcMlParentType::Unknown);
                self.delete_item_in_cache(item_id);
                ModelCacheAction::DeleteItemInCache(item_id)
            }
            MlEvent::AlbumUpdated { entity_id } => {
                let item_id = MlItemId::new(entity_id, VlcMlParentType::Unknown);
                self.update_item_in_cache(item_id);
                ModelCacheAction::UpdateItemInCache(item_id)
            }
            MlEvent::ArtistDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Artist
                    && entity_id == self.parent.id
                {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            MlEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Genre
                    && entity_id == self.parent.id
                {
                    self.reset_count = self.reset_count.saturating_add(1);
                    ModelCacheAction::ResetRequested
                } else {
                    ModelCacheAction::None
                }
            }
            _ => ModelCacheAction::ForwardToBaseModel,
        }
    }

    /// Port of `MLAlbumModel::itemRoleData`.
    pub fn item_role_data(&self, item: &MlAlbum, role: i32) -> AlbumRoleValue {
        match AlbumRole::from_raw(role) {
            Some(AlbumRole::AlbumId) => AlbumRoleValue::Id(item.id()),
            Some(AlbumRole::AlbumTitle) => AlbumRoleValue::Text(item.title().to_owned()),
            Some(AlbumRole::AlbumReleaseYear) => AlbumRoleValue::UInt(item.release_year()),
            Some(AlbumRole::AlbumShortSummary) => {
                AlbumRoleValue::Text(item.short_summary().to_owned())
            }
            Some(AlbumRole::AlbumCover) => AlbumRoleValue::Text(item.cover().to_owned()),
            Some(AlbumRole::AlbumMainArtist) => AlbumRoleValue::Text(item.artist().to_owned()),
            Some(AlbumRole::AlbumNbTracks) => AlbumRoleValue::UInt(item.nb_tracks()),
            Some(AlbumRole::AlbumDuration) => AlbumRoleValue::Duration(item.duration()),
            Some(AlbumRole::AlbumTitleFirstSymbol) => {
                AlbumRoleValue::Text(get_first_symbol(item.title()))
            }
            Some(AlbumRole::AlbumMainArtistFirstSymbol) => {
                AlbumRoleValue::Text(get_first_symbol(item.artist()))
            }
            None => AlbumRoleValue::Empty,
        }
    }

    /// Port of `MLAlbumModel::createMLLoader`.
    pub const fn create_ml_loader(&self) -> MlAlbumLoader {
        MlAlbumLoader::new(self.parent)
    }

    /// Helper mirroring `MLBaseModel::deleteItemInCache`.
    fn delete_item_in_cache(&mut self, item_id: MlItemId) {
        self.cache.retain(|entry| entry.id() != item_id);
    }

    /// Helper mirroring `MLBaseModel::updateItemInCache` (which triggers `resetRequested`).
    fn update_item_in_cache(&mut self, _item_id: MlItemId) {
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        albums: Vec<VlcMlAlbum>,
    }

    impl MediaLibraryAlbumBackend for MockBackend {
        fn count_albums(&self, _query: &VlcMlQueryParams) -> VlcResult<usize> {
            Ok(self.albums.len())
        }

        fn count_albums_of(
            &self,
            _query: &VlcMlQueryParams,
            _parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> VlcResult<usize> {
            Ok(self
                .albums
                .iter()
                .filter(|a| a.artist_id == parent_id)
                .count())
        }

        fn list_albums(&self, _query: &VlcMlQueryParams) -> VlcResult<Vec<VlcMlAlbum>> {
            Ok(self.albums.clone())
        }

        fn list_albums_of(
            &self,
            _query: &VlcMlQueryParams,
            _parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> VlcResult<Vec<VlcMlAlbum>> {
            Ok(self
                .albums
                .iter()
                .filter(|a| a.artist_id == parent_id)
                .cloned()
                .collect())
        }

        fn get_album(&self, album_id: i64) -> VlcResult<Option<VlcMlAlbum>> {
            Ok(self.albums.iter().find(|a| a.id == album_id).cloned())
        }
    }

    fn sample_album(id: i64, artist_id: i64, title: &str, artist: &str) -> VlcMlAlbum {
        VlcMlAlbum {
            id,
            title: title.to_owned(),
            summary: "Studio release".to_owned(),
            thumbnails: [
                VlcMlThumbnail {
                    mrl: "file:///cover.jpg".to_owned(),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail::default(),
            ],
            artist: artist.to_owned(),
            artist_id,
            nb_tracks: 10,
            nb_present_tracks: 10,
            nb_discs: 1,
            duration_ms: 245_000,
            year: 2020,
            is_favorite: false,
        }
    }

    #[test]
    fn role_names_and_sorting_criteria_match_upstream() {
        let model = MlAlbumModel::new();
        let roles = model.role_names();
        assert_eq!(roles.len(), 10);
        assert_eq!(roles.get(&(AlbumRole::AlbumId as i32)), Some(&"id"));
        assert_eq!(
            roles.get(&(AlbumRole::AlbumShortSummary as i32)),
            Some(&"shortsummary")
        );
        assert_eq!(
            roles.get(&(AlbumRole::AlbumMainArtistFirstSymbol as i32)),
            Some(&"main_artist_first_symbol")
        );

        assert_eq!(model.name_to_criteria("id"), VlcMlSortingCriteria::Default);
        assert_eq!(model.name_to_criteria("title"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("release_year"),
            VlcMlSortingCriteria::ReleaseDate
        );
        assert_eq!(
            model.name_to_criteria("main_artist"),
            VlcMlSortingCriteria::Artist
        );
        assert_eq!(
            model.name_to_criteria("duration"),
            VlcMlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("nb_tracks"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn item_role_data_and_first_symbol_extraction() {
        let model = MlAlbumModel::new();
        let album = MlAlbum::from_vlc_ml_album(&sample_album(42, 7, "kind of blue", "1959 Band"));

        assert_eq!(
            model.item_role_data(&album, AlbumRole::AlbumId as i32),
            AlbumRoleValue::Id(MlItemId::new(42, VlcMlParentType::Album))
        );
        assert_eq!(
            model.item_role_data(&album, AlbumRole::AlbumTitleFirstSymbol as i32),
            AlbumRoleValue::Text("K".to_owned())
        );
        assert_eq!(
            model.item_role_data(&album, AlbumRole::AlbumMainArtistFirstSymbol as i32),
            AlbumRoleValue::Text("#".to_owned())
        );
        assert_eq!(
            model.item_role_data(&album, AlbumRole::AlbumDuration as i32),
            AlbumRoleValue::Duration(AlbumDuration::from_ms(245_000))
        );
        assert_eq!(model.item_role_data(&album, 9999), AlbumRoleValue::Empty);
    }

    #[test]
    fn event_handling_updates_state_and_filters_by_parent() {
        let mut model = MlAlbumModel::with_parent(MlItemId::new(7, VlcMlParentType::Artist));
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumAdded { entity_id: 1 }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(model.reset_count, 1);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::ArtistDeleted { entity_id: 99 }),
            ModelCacheAction::None
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::ArtistDeleted { entity_id: 7 }),
            ModelCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::GenreDeleted { entity_id: 7 }),
            ModelCacheAction::None
        );
        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::MediaAdded { entity_id: 5 }),
            ModelCacheAction::ForwardToBaseModel
        );
    }

    #[test]
    fn loader_count_load_and_load_item_by_id() {
        let backend = MockBackend {
            albums: vec![
                sample_album(1, 10, "Alpha", "Artist A"),
                sample_album(2, 20, "Beta", "Artist B"),
            ],
        };
        let query = VlcMlQueryParams::default();

        let root_loader = MlAlbumModel::new().create_ml_loader();
        assert_eq!(root_loader.count(&backend, &query).unwrap(), 2);
        assert_eq!(root_loader.load(&backend, &query).unwrap().len(), 2);

        let artist_loader =
            MlAlbumModel::with_parent(MlItemId::new(10, VlcMlParentType::Artist)).create_ml_loader();
        assert_eq!(artist_loader.count(&backend, &query).unwrap(), 1);
        let loaded = artist_loader.load(&backend, &query).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title(), "Alpha");

        let fetched = artist_loader
            .load_item_by_id(&backend, MlItemId::new(2, VlcMlParentType::Album))
            .unwrap()
            .unwrap();
        assert_eq!(fetched.title(), "Beta");

        let bad_type =
            artist_loader.load_item_by_id(&backend, MlItemId::new(2, VlcMlParentType::Artist));
        assert!(matches!(bad_type, Err(VlcError::InvalidArg(_))));
    }
}
