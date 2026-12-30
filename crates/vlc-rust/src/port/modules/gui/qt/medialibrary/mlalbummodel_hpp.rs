//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlalbummodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlalbummodel.hpp` (paired with `mlalbummodel.cpp`)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Defines the Qt/QML album list model contract (`MLAlbumModel`), including
//! item roles (`MLAlbumModel::Roles`), sorting criteria mapping, media-library
//! event handling, and the `MLAlbumModel::Loader` cache-loader operation
//! interface.

use std::collections::HashMap;

use crate::prelude::*;

/// Base numeric offset for custom Qt item data roles (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Data roles exposed by `MLAlbumModel` (`MLAlbumModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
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
    /// All album roles in upstream declaration order.
    pub const ALL: [Self; 10] = [
        Self::AlbumId,
        Self::AlbumTitle,
        Self::AlbumReleaseYear,
        Self::AlbumShortSummary,
        Self::AlbumCover,
        Self::AlbumMainArtist,
        Self::AlbumNbTracks,
        Self::AlbumDuration,
        Self::AlbumTitleFirstSymbol,
        Self::AlbumMainArtistFirstSymbol,
    ];

    /// Converts a raw integer role identifier to an [`AlbumRole`].
    pub const fn from_i32(role: i32) -> Option<Self> {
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

    /// Returns the QML role name string corresponding to `MLAlbumModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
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

/// Media-library parent entity category (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    Folder,
    Group,
}

/// Strongly typed media-library item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlItemId {
    pub id: i64,
    pub parent_type: MlParentType,
}

impl MlItemId {
    pub const fn new(id: i64, parent_type: MlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id > 0
    }
}

/// Media-library sorting criteria (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlSortingCriteria {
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
    Filename,
    TrackNumber,
}

/// Query parameters passed to media-library list/count calls (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub offset: u32,
    pub limit: u32,
}

/// Album item snapshot (`MLAlbum` / `vlc_ml_album_t` projection).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlAlbumItem {
    pub id: MlItemId,
    pub title: String,
    pub release_year: u32,
    pub short_summary: String,
    pub cover: String,
    pub main_artist: String,
    pub nb_tracks: u32,
    /// Total album duration in VLC ticks (microseconds).
    pub duration: VlcTick,
}

impl MlAlbumItem {
    /// Extracts the uppercase leading grouping symbol (similar to VLC's `getFirstSymbol`).
    pub fn first_symbol(text: &str) -> String {
        let trimmed = text.trim_start();
        match trimmed.chars().next() {
            Some(ch) if ch.is_ascii_alphabetic() => ch.to_ascii_uppercase().to_string(),
            Some(ch) if ch.is_alphabetic() => ch.to_uppercase().to_string(),
            Some(_) => "#".to_string(),
            None => String::new(),
        }
    }
}

/// Media-library event payload (`MLEvent` / `vlc_ml_event_t` subset handled by `MLAlbumModel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEvent {
    AlbumAdded { entity_id: i64 },
    AlbumDeleted { entity_id: i64 },
    AlbumUpdated { entity_id: i64 },
    ArtistDeleted { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    Other,
}

/// Action requested/performed in response to an [`MlEvent`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MlEventOutcome {
    ResetRequested,
    DeleteFromCache(MlItemId),
    UpdateInCache(MlItemId),
    DelegateToBase,
}

/// Read-only media-library backend interface used by [`MlAlbumLoader`].
pub trait MlAlbumDataSource {
    fn count_albums(&self, query: &MlQueryParams) -> VlcResult<usize>;
    fn count_albums_of(
        &self,
        query: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> VlcResult<usize>;
    fn list_albums(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAlbumItem>>;
    fn list_albums_of(
        &self,
        query: &MlQueryParams,
        parent_type: MlParentType,
        parent_id: i64,
    ) -> VlcResult<Vec<MlAlbumItem>>;
    fn get_album(&self, album_id: i64) -> VlcResult<Option<MlAlbumItem>>;
}

/// Cache-loader operations contract (`MLListCacheLoader::MLOp`).
pub trait MlAlbumLoaderOp {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize>;
    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAlbumItem>>;
    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlAlbumItem>>;
}

/// Concrete album cache-loader operation (`MLAlbumModel::Loader`).
#[derive(Debug, Clone)]
pub struct MlAlbumLoader<S> {
    pub parent: MlItemId,
    pub search_pattern: Option<String>,
    pub sort: MlSortingCriteria,
    pub sort_desc: bool,
    pub favorite_only: bool,
    source: S,
}

impl<S> MlAlbumLoader<S> {
    pub fn new(
        parent: MlItemId,
        search_pattern: Option<String>,
        sort: MlSortingCriteria,
        sort_desc: bool,
        favorite_only: bool,
        source: S,
    ) -> Self {
        Self {
            parent,
            search_pattern,
            sort,
            sort_desc,
            favorite_only,
            source,
        }
    }

    /// Builds [`MlQueryParams`] for a paginated slice (`MLOp::getQueryParams`).
    pub fn query_params(&self, offset: u32, limit: u32) -> MlQueryParams {
        MlQueryParams {
            search_pattern: self.search_pattern.clone(),
            sort: self.sort,
            desc: self.sort_desc,
            favorite_only: self.favorite_only,
            offset,
            limit,
        }
    }

    pub fn source(&self) -> &S {
        &self.source
    }
}

impl<S: MlAlbumDataSource> MlAlbumLoaderOp for MlAlbumLoader<S> {
    fn count(&self, query: &MlQueryParams) -> VlcResult<usize> {
        if self.parent.id <= 0 {
            self.source.count_albums(query)
        } else {
            self.source
                .count_albums_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAlbumItem>> {
        if self.parent.id <= 0 {
            self.source.list_albums(query)
        } else {
            self.source
                .list_albums_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load_item_by_id(&self, item_id: MlItemId) -> VlcResult<Option<MlAlbumItem>> {
        if item_id.parent_type != MlParentType::Album {
            return Err(VlcError::InvalidArg(format!(
                "expected MlParentType::Album, got {:?}",
                item_id.parent_type
            )));
        }
        self.source.get_album(item_id.id)
    }
}

/// Pure-Rust representation of `MLAlbumModel` (`modules/gui/qt/medialibrary/mlalbummodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct MlAlbumModel {
    pub parent: MlItemId,
    pub favorite_only: bool,
    pub sorting_criteria: MlSortingCriteria,
    pub sort_desc: bool,
    pub search_pattern: Option<String>,
    pub needs_reset: bool,
    cache: Vec<MlAlbumItem>,
}

impl MlAlbumModel {
    /// Creates an empty [`MlAlbumModel`] with default sorting and no parent filter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an [`MlAlbumModel`] scoped to a parent entity (e.g., Artist or Genre).
    pub fn with_parent(parent: MlItemId) -> Self {
        Self {
            parent,
            ..Self::default()
        }
    }

    /// Returns the role-id to role-name mapping (`MLAlbumModel::roleNames()`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        AlbumRole::ALL
            .iter()
            .map(|&role| (role as i32, role.role_name()))
            .collect()
    }

    /// Maps a QML sort column name to a media-library sorting criterion
    /// (`MLAlbumModel::nameToCriteria()`).
    pub fn name_to_criteria(&self, name: &str) -> MlSortingCriteria {
        match name {
            "id" => MlSortingCriteria::Default,
            "title" => MlSortingCriteria::Alpha,
            "release_year" => MlSortingCriteria::ReleaseDate,
            "main_artist" => MlSortingCriteria::Artist,
            "duration" => MlSortingCriteria::Duration,
            _ => MlSortingCriteria::Default,
        }
    }

    /// Extracts role data for an [`MlAlbumItem`] (`MLAlbumModel::itemRoleData()`).
    pub fn item_role_data(&self, item: &MlAlbumItem, role: i32) -> Option<VlcValue> {
        match AlbumRole::from_i32(role)? {
            AlbumRole::AlbumId => Some(VlcValue::Int(item.id.id)),
            AlbumRole::AlbumTitle => Some(VlcValue::String(item.title.clone())),
            AlbumRole::AlbumReleaseYear => Some(VlcValue::Int(i64::from(item.release_year))),
            AlbumRole::AlbumShortSummary => Some(VlcValue::String(item.short_summary.clone())),
            AlbumRole::AlbumCover => Some(VlcValue::String(item.cover.clone())),
            AlbumRole::AlbumMainArtist => Some(VlcValue::String(item.main_artist.clone())),
            AlbumRole::AlbumNbTracks => Some(VlcValue::Int(i64::from(item.nb_tracks))),
            AlbumRole::AlbumDuration => Some(VlcValue::Int(item.duration)),
            AlbumRole::AlbumTitleFirstSymbol => {
                Some(VlcValue::String(MlAlbumItem::first_symbol(&item.title)))
            }
            AlbumRole::AlbumMainArtistFirstSymbol => Some(VlcValue::String(
                MlAlbumItem::first_symbol(&item.main_artist),
            )),
        }
    }

    /// Handles a media-library event (`MLAlbumModel::onVlcMlEvent()`).
    pub fn on_vlc_ml_event(&mut self, event: &MlEvent) -> MlEventOutcome {
        match *event {
            MlEvent::AlbumAdded { .. } => {
                self.needs_reset = true;
                MlEventOutcome::ResetRequested
            }
            MlEvent::AlbumDeleted { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                self.cache.retain(|item| item.id.id != entity_id);
                MlEventOutcome::DeleteFromCache(item_id)
            }
            MlEvent::AlbumUpdated { entity_id } => {
                let item_id = MlItemId::new(entity_id, MlParentType::Unknown);
                MlEventOutcome::UpdateInCache(item_id)
            }
            MlEvent::ArtistDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Artist
                    && entity_id == self.parent.id
                {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::DelegateToBase
                }
            }
            MlEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == MlParentType::Genre
                    && entity_id == self.parent.id
                {
                    self.needs_reset = true;
                    MlEventOutcome::ResetRequested
                } else {
                    MlEventOutcome::DelegateToBase
                }
            }
            MlEvent::Other => MlEventOutcome::DelegateToBase,
        }
    }

    /// Creates a cache loader bound to this model's current filter/sort state
    /// (`MLAlbumModel::createMLLoader()`).
    pub fn create_ml_loader<S>(&self, source: S) -> MlAlbumLoader<S> {
        MlAlbumLoader::new(
            self.parent,
            self.search_pattern.clone(),
            self.sorting_criteria,
            self.sort_desc,
            self.favorite_only,
            source,
        )
    }

    /// Replaces the cached album items and clears `needs_reset`.
    pub fn set_cache(&mut self, items: Vec<MlAlbumItem>) {
        self.cache = items;
        self.needs_reset = false;
    }

    /// Returns cached album items.
    pub fn items(&self) -> &[MlAlbumItem] {
        &self.cache
    }

    /// Returns a cached item by row index.
    pub fn get(&self, index: usize) -> Option<&MlAlbumItem> {
        self.cache.get(index)
    }

    /// Returns the number of currently cached album items.
    pub fn len(&self) -> usize {
        self.cache.len()
    }

    /// Returns `true` if no album items are cached.
    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAlbumSource {
        albums: Vec<MlAlbumItem>,
    }

    impl MlAlbumDataSource for MockAlbumSource {
        fn count_albums(&self, _query: &MlQueryParams) -> VlcResult<usize> {
            Ok(self.albums.len())
        }

        fn count_albums_of(
            &self,
            _query: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> VlcResult<usize> {
            Ok(self
                .albums
                .iter()
                .filter(|a| a.id.parent_type == parent_type && a.id.id == parent_id)
                .count())
        }

        fn list_albums(&self, query: &MlQueryParams) -> VlcResult<Vec<MlAlbumItem>> {
            let start = usize::min(query.offset as usize, self.albums.len());
            let end = if query.limit == 0 {
                self.albums.len()
            } else {
                usize::min(start.saturating_add(query.limit as usize), self.albums.len())
            };
            Ok(self.albums[start..end].to_vec())
        }

        fn list_albums_of(
            &self,
            _query: &MlQueryParams,
            parent_type: MlParentType,
            parent_id: i64,
        ) -> VlcResult<Vec<MlAlbumItem>> {
            Ok(self
                .albums
                .iter()
                .filter(|a| a.id.parent_type == parent_type && a.id.id == parent_id)
                .cloned()
                .collect())
        }

        fn get_album(&self, album_id: i64) -> VlcResult<Option<MlAlbumItem>> {
            Ok(self.albums.iter().find(|a| a.id.id == album_id).cloned())
        }
    }

    fn sample_album(id: i64, title: &str, artist: &str) -> MlAlbumItem {
        MlAlbumItem {
            id: MlItemId::new(id, MlParentType::Album),
            title: title.to_string(),
            release_year: 2020,
            short_summary: "Summary".to_string(),
            cover: "file:///cover.jpg".to_string(),
            main_artist: artist.to_string(),
            nb_tracks: 12,
            duration: vlc_tick_from_sec(2400),
        }
    }

    #[test]
    fn role_names_and_criteria_mapping() {
        let model = MlAlbumModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 10);
        assert_eq!(names.get(&(AlbumRole::AlbumId as i32)), Some(&"id"));
        assert_eq!(names.get(&(AlbumRole::AlbumTitle as i32)), Some(&"title"));
        assert_eq!(
            names.get(&(AlbumRole::AlbumMainArtistFirstSymbol as i32)),
            Some(&"main_artist_first_symbol")
        );

        assert_eq!(model.name_to_criteria("id"), MlSortingCriteria::Default);
        assert_eq!(model.name_to_criteria("title"), MlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("release_year"),
            MlSortingCriteria::ReleaseDate
        );
        assert_eq!(
            model.name_to_criteria("main_artist"),
            MlSortingCriteria::Artist
        );
        assert_eq!(
            model.name_to_criteria("duration"),
            MlSortingCriteria::Duration
        );
        assert_eq!(
            model.name_to_criteria("unknown"),
            MlSortingCriteria::Default
        );
    }

    #[test]
    fn item_role_data_extraction() {
        let model = MlAlbumModel::new();
        let item = sample_album(42, "kind of blue", "miles davis");

        assert_eq!(
            model.item_role_data(&item, AlbumRole::AlbumId as i32),
            Some(VlcValue::Int(42))
        );
        assert_eq!(
            model.item_role_data(&item, AlbumRole::AlbumTitleFirstSymbol as i32),
            Some(VlcValue::String("K".to_string()))
        );
        assert_eq!(
            model.item_role_data(&item, AlbumRole::AlbumMainArtistFirstSymbol as i32),
            Some(VlcValue::String("M".to_string()))
        );
        assert_eq!(
            model.item_role_data(&item, AlbumRole::AlbumDuration as i32),
            Some(VlcValue::Int(vlc_tick_from_sec(2400)))
        );
        assert_eq!(model.item_role_data(&item, -1), None);
    }

    #[test]
    fn event_handling_updates_cache_and_reset_state() {
        let mut model = MlAlbumModel::with_parent(MlItemId::new(7, MlParentType::Artist));
        model.set_cache(vec![
            sample_album(1, "Alpha", "Artist A"),
            sample_album(2, "Beta", "Artist B"),
        ]);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::AlbumDeleted { entity_id: 1 }),
            MlEventOutcome::DeleteFromCache(MlItemId::new(1, MlParentType::Unknown))
        );
        assert_eq!(model.len(), 1);
        assert_eq!(model.get(0).map(|a| a.id.id), Some(2));

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::ArtistDeleted { entity_id: 99 }),
            MlEventOutcome::DelegateToBase
        );
        assert!(!model.needs_reset);

        assert_eq!(
            model.on_vlc_ml_event(&MlEvent::ArtistDeleted { entity_id: 7 }),
            MlEventOutcome::ResetRequested
        );
        assert!(model.needs_reset);
    }

    #[test]
    fn loader_queries_and_validates_item_type() {
        let source = MockAlbumSource {
            albums: vec![
                sample_album(10, "One", "Artist"),
                sample_album(20, "Two", "Artist"),
            ],
        };
        let model = MlAlbumModel::new();
        let loader = model.create_ml_loader(source);
        let qp = loader.query_params(0, 10);

        assert_eq!(loader.count(&qp).unwrap(), 2);
        assert_eq!(loader.load(&qp).unwrap().len(), 2);
        assert_eq!(
            loader
                .load_item_by_id(MlItemId::new(20, MlParentType::Album))
                .unwrap()
                .map(|a| a.title),
            Some("Two".to_string())
        );
        assert!(
            loader
                .load_item_by_id(MlItemId::new(20, MlParentType::Artist))
                .is_err()
        );
    }
}
