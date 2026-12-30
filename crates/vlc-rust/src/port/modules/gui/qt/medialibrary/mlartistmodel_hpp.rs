//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlartistmodel.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/medialibrary/mlartistmodel.hpp` (VideoLAN / VLC)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later
//!
//! This module provides the pure-Rust equivalent of `MLArtistModel`, its
//! `Roles` enumeration, sorting-criteria mapping, media-library event
//! dispatch, and `MLArtistModel::Loader` (`MLListCacheLoader::MLOp`) contract.

use std::collections::HashMap;

use crate::prelude::*;

/// Base user-role offset matching `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Invalid item ID sentinel matching `INVALID_MLITEMID_ID` in `mlqmltypes.hpp`.
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Item data roles exposed by `MLArtistModel` to QML / UI views.
///
/// Mirrors `MLArtistModel::Roles` from `mlartistmodel.hpp`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum ArtistRole {
    /// `ARTIST_ID = Qt::UserRole + 1`
    ArtistId = QT_USER_ROLE + 1,
    /// `ARTIST_NAME`
    ArtistName = QT_USER_ROLE + 2,
    /// `ARTIST_SHORT_BIO`
    ArtistShortBio = QT_USER_ROLE + 3,
    /// `ARTIST_COVER`
    ArtistCover = QT_USER_ROLE + 4,
    /// `ARTIST_NB_ALBUMS`
    ArtistNbAlbums = QT_USER_ROLE + 5,
    /// `ARTIST_NB_TRACKS`
    ArtistNbTracks = QT_USER_ROLE + 6,
}

impl ArtistRole {
    /// All roles in declaration order.
    pub const ALL: [Self; 6] = [
        Self::ArtistId,
        Self::ArtistName,
        Self::ArtistShortBio,
        Self::ArtistCover,
        Self::ArtistNbAlbums,
        Self::ArtistNbTracks,
    ];

    /// Numeric integer role value (`int role`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Role name string matching `MLArtistModel::roleNames()`.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::ArtistId => "id",
            Self::ArtistName => "name",
            Self::ArtistShortBio => "short_bio",
            Self::ArtistCover => "cover",
            Self::ArtistNbAlbums => "nb_albums",
            Self::ArtistNbTracks => "nb_tracks",
        }
    }

    /// Converts a raw integer role code into `ArtistRole`, if valid.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::ArtistId as i32 => Some(Self::ArtistId),
            x if x == Self::ArtistName as i32 => Some(Self::ArtistName),
            x if x == Self::ArtistShortBio as i32 => Some(Self::ArtistShortBio),
            x if x == Self::ArtistCover as i32 => Some(Self::ArtistCover),
            x if x == Self::ArtistNbAlbums as i32 => Some(Self::ArtistNbAlbums),
            x if x == Self::ArtistNbTracks as i32 => Some(Self::ArtistNbTracks),
            _ => None,
        }
    }
}

/// Type alias preserving the C++ nested enum name `MLArtistModel::Roles`.
pub type Roles = ArtistRole;

/// Media library parent entity type (`enum vlc_ml_parent_type`).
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

impl VlcMlParentType {
    /// Returns the upstream `VLC_ML_PARENT_*` identifier string.
    pub const fn as_vlc_name(self) -> &'static str {
        match self {
            Self::Unknown => "UNKNOWN",
            Self::Album => "VLC_ML_PARENT_ALBUM",
            Self::Artist => "VLC_ML_PARENT_ARTIST",
            Self::Show => "VLC_ML_PARENT_SHOW",
            Self::Genre => "VLC_ML_PARENT_GENRE",
            Self::Group => "VLC_ML_PARENT_GROUP",
            Self::Folder => "VLC_ML_PARENT_FOLDER",
            Self::Playlist => "VLC_ML_PARENT_PLAYLIST",
        }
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

/// Identifier of a medialibrary item or parent scope (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLItemId {
    pub id: i64,
    pub parent_type: VlcMlParentType,
}

impl Default for MLItemId {
    fn default() -> Self {
        Self {
            id: INVALID_MLITEMID_ID,
            parent_type: VlcMlParentType::Unknown,
        }
    }
}

impl MLItemId {
    pub const fn new(id: i64, parent_type: VlcMlParentType) -> Self {
        Self { id, parent_type }
    }

    pub const fn is_valid(self) -> bool {
        self.id != INVALID_MLITEMID_ID
    }

    pub const fn has_parent(self) -> bool {
        !matches!(self.parent_type, VlcMlParentType::Unknown)
    }

    /// Formats the ID as `"<PARENT_TYPE> - <id>"` matching `MLItemId::toString()`.
    pub fn to_vlc_string(self) -> String {
        format!("{} - {}", self.parent_type.as_vlc_name(), self.id)
    }
}

/// Generic query parameters for medialibrary listing/counting (`vlc_ml_query_params_t`).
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

/// Pure-Rust representation of `MLArtist` (`mlartist.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLArtist {
    pub id: MLItemId,
    pub name: String,
    pub short_bio: String,
    pub cover: String,
    pub nb_albums: u32,
    pub nb_tracks: u32,
}

impl MLArtist {
    pub fn new(
        id: i64,
        name: impl Into<String>,
        short_bio: impl Into<String>,
        cover: impl Into<String>,
        nb_albums: u32,
        nb_tracks: u32,
    ) -> Self {
        Self {
            id: MLItemId::new(id, VlcMlParentType::Artist),
            name: name.into(),
            short_bio: short_bio.into(),
            cover: cover.into(),
            nb_albums,
            nb_tracks,
        }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_short_bio(&self) -> &str {
        &self.short_bio
    }

    pub fn get_cover(&self) -> &str {
        &self.cover
    }

    pub const fn get_nb_albums(&self) -> u32 {
        self.nb_albums
    }

    pub const fn get_nb_tracks(&self) -> u32 {
        self.nb_tracks
    }
}

/// Simplified medialibrary event (`MLEvent` from `mlevent.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MLEvent {
    ArtistAdded { entity_id: i64 },
    ArtistUpdated { entity_id: i64 },
    ArtistDeleted { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    Other { event_code: i32 },
}

/// Cache/model action resulting from `MLArtistModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MLArtistCacheAction {
    ResetRequested,
    UpdateItem(MLItemId),
    DeleteItem(MLItemId),
    Ignored,
    ForwardToBase,
}

/// Backend operations matching the C++ `vlc_medialibrary_t` artist query functions
/// used by `MLArtistModel::Loader`.
pub trait VlcMediaLibraryArtistBackend {
    /// Mirrors `vlc_ml_count_artists(ml, queryParam, include_all)`.
    fn count_artists(&self, query: &VlcMlQueryParams, include_all: bool) -> usize;

    /// Mirrors `vlc_ml_count_artists_of(ml, queryParam, parent_type, parent_id)`.
    fn count_artists_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> usize;

    /// Mirrors `vlc_ml_list_artists(ml, queryParam, include_all)`.
    fn list_artists(&self, query: &VlcMlQueryParams, include_all: bool) -> Vec<MLArtist>;

    /// Mirrors `vlc_ml_list_artist_of(ml, queryParam, parent_type, parent_id)`.
    fn list_artists_of(
        &self,
        query: &VlcMlQueryParams,
        parent_type: VlcMlParentType,
        parent_id: i64,
    ) -> Vec<MLArtist>;

    /// Mirrors `vlc_ml_get_artist(ml, id)`.
    fn get_artist(&self, id: i64) -> Option<MLArtist>;
}

/// Loader contract mirroring `MLListCacheLoader::MLOp` for artist items.
pub trait MLListCacheArtistOp {
    fn count<B: VlcMediaLibraryArtistBackend>(&self, ml: &B, query: &VlcMlQueryParams) -> usize;
    fn load<B: VlcMediaLibraryArtistBackend>(&self, ml: &B, query: &VlcMlQueryParams) -> Vec<MLArtist>;
    fn load_item_by_id<B: VlcMediaLibraryArtistBackend>(
        &self,
        ml: &B,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLArtist>>;
}

/// Pure-Rust port of `MLArtistModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MLArtistModelLoader {
    pub parent: MLItemId,
}

impl MLArtistModelLoader {
    pub const fn new(parent: MLItemId) -> Self {
        Self { parent }
    }
}

impl MLListCacheArtistOp for MLArtistModelLoader {
    fn count<B: VlcMediaLibraryArtistBackend>(&self, ml: &B, query: &VlcMlQueryParams) -> usize {
        if self.parent.id <= 0 {
            ml.count_artists(query, false)
        } else {
            ml.count_artists_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load<B: VlcMediaLibraryArtistBackend>(&self, ml: &B, query: &VlcMlQueryParams) -> Vec<MLArtist> {
        if self.parent.id <= 0 {
            ml.list_artists(query, false)
        } else {
            ml.list_artists_of(query, self.parent.parent_type, self.parent.id)
        }
    }

    fn load_item_by_id<B: VlcMediaLibraryArtistBackend>(
        &self,
        ml: &B,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLArtist>> {
        if item_id.parent_type != VlcMlParentType::Artist {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_ARTIST, got {}",
                item_id.parent_type.as_vlc_name()
            )));
        }
        Ok(ml.get_artist(item_id.id))
    }
}

/// Pure-Rust port of `MLArtistModel` (`modules/gui/qt/medialibrary/mlartistmodel.hpp`).
#[derive(Debug, Clone, Default)]
pub struct MLArtistModel {
    parent: MLItemId,
    reset_requested_count: usize,
    pending_updates: Vec<MLItemId>,
    pending_deletions: Vec<MLItemId>,
    base_forwarded_count: usize,
}

impl MLArtistModel {
    /// Constructs an `MLArtistModel` with an unset root parent (`INVALID_MLITEMID_ID`).
    pub const fn new() -> Self {
        Self {
            parent: MLItemId {
                id: INVALID_MLITEMID_ID,
                parent_type: VlcMlParentType::Unknown,
            },
            reset_requested_count: 0,
            pending_updates: Vec::new(),
            pending_deletions: Vec::new(),
            base_forwarded_count: 0,
        }
    }

    /// Constructs an `MLArtistModel` scoped to a parent item (e.g. a genre).
    pub const fn with_parent(parent: MLItemId) -> Self {
        Self {
            parent,
            reset_requested_count: 0,
            pending_updates: Vec::new(),
            pending_deletions: Vec::new(),
            base_forwarded_count: 0,
        }
    }

    /// Returns the configured parent `MLItemId`.
    pub const fn parent_id(&self) -> MLItemId {
        self.parent
    }

    /// Updates the parent `MLItemId`.
    pub fn set_parent_id(&mut self, parent: MLItemId) {
        self.parent = parent;
    }

    /// Resets the parent `MLItemId` to `Unknown` / `INVALID_MLITEMID_ID`.
    pub fn unset_parent_id(&mut self) {
        self.parent = MLItemId::default();
    }

    /// Returns the Qt role-name mapping (`MLArtistModel::roleNames() const override`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        let mut map = HashMap::with_capacity(ArtistRole::ALL.len());
        for role in ArtistRole::ALL {
            map.insert(role.as_i32(), role.role_name());
        }
        map
    }

    /// Extracts role data for a single `MLArtist` item (`MLArtistModel::itemRoleData`).
    ///
    /// Returns `None` for unrecognized role codes (mirroring `QVariant()`).
    pub fn item_role_data(&self, item: &MLArtist, role: i32) -> Option<VlcValue> {
        match ArtistRole::from_i32(role)? {
            ArtistRole::ArtistId => Some(VlcValue::Int(item.get_id().id)),
            ArtistRole::ArtistName => Some(VlcValue::String(item.get_name().to_owned())),
            ArtistRole::ArtistShortBio => Some(VlcValue::String(item.get_short_bio().to_owned())),
            ArtistRole::ArtistCover => Some(VlcValue::String(item.get_cover().to_owned())),
            ArtistRole::ArtistNbAlbums => Some(VlcValue::Int(i64::from(item.get_nb_albums()))),
            ArtistRole::ArtistNbTracks => Some(VlcValue::Int(i64::from(item.get_nb_tracks()))),
        }
    }

    /// Maps a QML/column name to `vlc_ml_sorting_criteria_t` (`MLArtistModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "name" => VlcMlSortingCriteria::Alpha,
            "nb_tracks" => VlcMlSortingCriteria::TrackNumber,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Creates a cache loader bound to this model's parent scope (`MLArtistModel::createMLLoader`).
    pub const fn create_ml_loader(&self) -> MLArtistModelLoader {
        MLArtistModelLoader::new(self.parent)
    }

    /// Processes a medialibrary event (`MLArtistModel::onVlcMlEvent`) and records the
    /// resulting cache action.
    pub fn on_vlc_ml_event(&mut self, event: &MLEvent) -> MLArtistCacheAction {
        match *event {
            MLEvent::ArtistAdded { .. } => {
                self.reset_requested_count += 1;
                MLArtistCacheAction::ResetRequested
            }
            MLEvent::ArtistUpdated { entity_id } => {
                let item_id = MLItemId::new(entity_id, VlcMlParentType::Unknown);
                self.pending_updates.push(item_id);
                MLArtistCacheAction::UpdateItem(item_id)
            }
            MLEvent::ArtistDeleted { entity_id } => {
                let item_id = MLItemId::new(entity_id, VlcMlParentType::Unknown);
                self.pending_deletions.push(item_id);
                MLArtistCacheAction::DeleteItem(item_id)
            }
            MLEvent::GenreDeleted { entity_id } => {
                if self.parent.id != 0
                    && self.parent.parent_type == VlcMlParentType::Genre
                    && self.parent.id == entity_id
                {
                    self.reset_requested_count += 1;
                    MLArtistCacheAction::ResetRequested
                } else {
                    MLArtistCacheAction::Ignored
                }
            }
            MLEvent::Other { .. } => {
                self.base_forwarded_count += 1;
                MLArtistCacheAction::ForwardToBase
            }
        }
    }

    /// Number of reset requests triggered via `on_vlc_ml_event`.
    pub const fn reset_requested_count(&self) -> usize {
        self.reset_requested_count
    }

    /// Item IDs queued for cache update via `on_vlc_ml_event`.
    pub fn pending_updates(&self) -> &[MLItemId] {
        &self.pending_updates
    }

    /// Item IDs queued for cache deletion via `on_vlc_ml_event`.
    pub fn pending_deletions(&self) -> &[MLItemId] {
        &self.pending_deletions
    }

    /// Number of events forwarded to `MLBaseModel::onVlcMlEvent`.
    pub const fn base_forwarded_count(&self) -> usize {
        self.base_forwarded_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestArtistBackend {
        artists: Vec<(MLArtist, Option<(VlcMlParentType, i64)>)>,
    }

    impl VlcMediaLibraryArtistBackend for TestArtistBackend {
        fn count_artists(&self, query: &VlcMlQueryParams, _include_all: bool) -> usize {
            self.list_artists(query, false).len()
        }

        fn count_artists_of(
            &self,
            query: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> usize {
            self.list_artists_of(query, parent_type, parent_id).len()
        }

        fn list_artists(&self, query: &VlcMlQueryParams, _include_all: bool) -> Vec<MLArtist> {
            let mut items: Vec<MLArtist> = self
                .artists
                .iter()
                .map(|(a, _)| a.clone())
                .filter(|a| {
                    query
                        .pattern
                        .as_deref()
                        .map(|p| a.name.to_lowercase().contains(&p.to_lowercase()))
                        .unwrap_or(true)
                })
                .collect();
            match query.sort {
                VlcMlSortingCriteria::Alpha | VlcMlSortingCriteria::Default => {
                    items.sort_by(|a, b| a.name.cmp(&b.name));
                }
                VlcMlSortingCriteria::TrackNumber => {
                    items.sort_by_key(|a| a.nb_tracks);
                }
                _ => {}
            }
            if query.desc {
                items.reverse();
            }
            items
                .into_iter()
                .skip(query.offset as usize)
                .take(if query.nb_results == 0 {
                    usize::MAX
                } else {
                    query.nb_results as usize
                })
                .collect()
        }

        fn list_artists_of(
            &self,
            query: &VlcMlQueryParams,
            parent_type: VlcMlParentType,
            parent_id: i64,
        ) -> Vec<MLArtist> {
            let filtered = TestArtistBackend {
                artists: self
                    .artists
                    .iter()
                    .filter(|(_, p)| *p == Some((parent_type, parent_id)))
                    .cloned()
                    .collect(),
            };
            filtered.list_artists(query, false)
        }

        fn get_artist(&self, id: i64) -> Option<MLArtist> {
            self.artists
                .iter()
                .find(|(a, _)| a.id.id == id)
                .map(|(a, _)| a.clone())
        }
    }

    #[test]
    fn roles_and_names_match_upstream_constants() {
        let model = MLArtistModel::new();
        assert_eq!(ArtistRole::ArtistId.as_i32(), QT_USER_ROLE + 1);
        assert_eq!(ArtistRole::ArtistName.as_i32(), QT_USER_ROLE + 2);
        assert_eq!(ArtistRole::ArtistShortBio.as_i32(), QT_USER_ROLE + 3);
        assert_eq!(ArtistRole::ArtistCover.as_i32(), QT_USER_ROLE + 4);
        assert_eq!(ArtistRole::ArtistNbAlbums.as_i32(), QT_USER_ROLE + 5);
        assert_eq!(ArtistRole::ArtistNbTracks.as_i32(), QT_USER_ROLE + 6);

        let names = model.role_names();
        assert_eq!(names.len(), 6);
        assert_eq!(names.get(&ArtistRole::ArtistId.as_i32()), Some(&"id"));
        assert_eq!(names.get(&ArtistRole::ArtistName.as_i32()), Some(&"name"));
        assert_eq!(names.get(&ArtistRole::ArtistShortBio.as_i32()), Some(&"short_bio"));
        assert_eq!(names.get(&ArtistRole::ArtistCover.as_i32()), Some(&"cover"));
        assert_eq!(names.get(&ArtistRole::ArtistNbAlbums.as_i32()), Some(&"nb_albums"));
        assert_eq!(names.get(&ArtistRole::ArtistNbTracks.as_i32()), Some(&"nb_tracks"));
    }

    #[test]
    fn item_role_data_and_sorting_criteria() {
        let model = MLArtistModel::new();
        let artist = MLArtist::new(42, "Miles Davis", "Jazz trumpeter", "file:///cover.jpg", 12, 98);

        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistId.as_i32()),
            Some(VlcValue::Int(42))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistName.as_i32()),
            Some(VlcValue::String("Miles Davis".to_owned()))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistShortBio.as_i32()),
            Some(VlcValue::String("Jazz trumpeter".to_owned()))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistCover.as_i32()),
            Some(VlcValue::String("file:///cover.jpg".to_owned()))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistNbAlbums.as_i32()),
            Some(VlcValue::Int(12))
        );
        assert_eq!(
            model.item_role_data(&artist, ArtistRole::ArtistNbTracks.as_i32()),
            Some(VlcValue::Int(98))
        );
        assert_eq!(model.item_role_data(&artist, 9999), None);

        assert_eq!(model.name_to_criteria("name"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("nb_tracks"),
            VlcMlSortingCriteria::TrackNumber
        );
        assert_eq!(
            model.name_to_criteria("unknown"),
            VlcMlSortingCriteria::Default
        );
    }

    #[test]
    fn event_handling_tracks_cache_actions() {
        let mut model = MLArtistModel::with_parent(MLItemId::new(7, VlcMlParentType::Genre));

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::ArtistAdded { entity_id: 1 }),
            MLArtistCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::ArtistUpdated { entity_id: 10 }),
            MLArtistCacheAction::UpdateItem(MLItemId::new(10, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::ArtistDeleted { entity_id: 11 }),
            MLArtistCacheAction::DeleteItem(MLItemId::new(11, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::GenreDeleted { entity_id: 99 }),
            MLArtistCacheAction::Ignored
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::GenreDeleted { entity_id: 7 }),
            MLArtistCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::Other { event_code: 999 }),
            MLArtistCacheAction::ForwardToBase
        );

        assert_eq!(model.reset_requested_count(), 2);
        assert_eq!(
            model.pending_updates(),
            &[MLItemId::new(10, VlcMlParentType::Unknown)]
        );
        assert_eq!(
            model.pending_deletions(),
            &[MLItemId::new(11, VlcMlParentType::Unknown)]
        );
        assert_eq!(model.base_forwarded_count(), 1);
    }

    #[test]
    fn loader_respects_parent_scope_and_validates_item_type() {
        let backend = TestArtistBackend {
            artists: vec![
                (
                    MLArtist::new(1, "Alpha", "", "", 1, 5),
                    Some((VlcMlParentType::Genre, 7)),
                ),
                (
                    MLArtist::new(2, "Beta", "", "", 2, 10),
                    Some((VlcMlParentType::Genre, 8)),
                ),
            ],
        };
        let query = VlcMlQueryParams::default();

        let root_loader = MLArtistModel::new().create_ml_loader();
        assert_eq!(root_loader.count(&backend, &query), 2);
        assert_eq!(root_loader.load(&backend, &query).len(), 2);

        let genre_loader =
            MLArtistModel::with_parent(MLItemId::new(7, VlcMlParentType::Genre)).create_ml_loader();
        assert_eq!(genre_loader.count(&backend, &query), 1);
        let loaded = genre_loader.load(&backend, &query);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].get_name(), "Alpha");

        assert_eq!(
            genre_loader
                .load_item_by_id(&backend, MLItemId::new(2, VlcMlParentType::Artist))
                .unwrap()
                .map(|a| a.name),
            Some("Beta".to_owned())
        );
        assert!(matches!(
            genre_loader.load_item_by_id(&backend, MLItemId::new(2, VlcMlParentType::Album)),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
