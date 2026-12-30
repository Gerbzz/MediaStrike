//! Pure-Rust port of `videolan/vlc` (`modules/gui/qt/medialibrary/mlgenremodel.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlgenremodel.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::collections::HashMap;

use crate::prelude::*;

/// Base Qt user role offset (`Qt::UserRole == 0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Default genre cover width (`260 * 3` for high-DPI rendering).
pub const MLGENREMODEL_COVER_WIDTH: i32 = 260 * 3;
/// Default genre cover height (`130 * 3` for high-DPI rendering).
pub const MLGENREMODEL_COVER_HEIGHT: i32 = 130 * 3;
/// Number of horizontal tiles in generated genre cover collages.
pub const MLGENREMODEL_COVER_COUNTX: i32 = 4;
/// Number of vertical tiles in generated genre cover collages.
pub const MLGENREMODEL_COVER_COUNTY: i32 = 2;
/// Blur radius applied to `Roles::GenreCover`.
pub const MLGENREMODEL_COVER_BLUR: i32 = 4;

/// QML model roles exposed by `MLGenreModel` (`MLGenreModel::Roles`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Roles {
    GenreId = QT_USER_ROLE + 1,
    GenreName = QT_USER_ROLE + 2,
    GenreNbTracks = QT_USER_ROLE + 3,
    GenreArtists = QT_USER_ROLE + 4,
    GenreTracks = QT_USER_ROLE + 5,
    GenreAlbums = QT_USER_ROLE + 6,
    GenreCover = QT_USER_ROLE + 7,
    GenreCoverNonBlur = QT_USER_ROLE + 8,
}

impl Roles {
    /// All roles in declaration order.
    pub const ALL: [Self; 8] = [
        Self::GenreId,
        Self::GenreName,
        Self::GenreNbTracks,
        Self::GenreArtists,
        Self::GenreTracks,
        Self::GenreAlbums,
        Self::GenreCover,
        Self::GenreCoverNonBlur,
    ];

    /// Converts a role variant to its integer Qt role ID.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw integer role ID into `Roles`, if recognized.
    pub const fn from_i32(role: i32) -> Option<Self> {
        match role {
            x if x == Self::GenreId as i32 => Some(Self::GenreId),
            x if x == Self::GenreName as i32 => Some(Self::GenreName),
            x if x == Self::GenreNbTracks as i32 => Some(Self::GenreNbTracks),
            x if x == Self::GenreArtists as i32 => Some(Self::GenreArtists),
            x if x == Self::GenreTracks as i32 => Some(Self::GenreTracks),
            x if x == Self::GenreAlbums as i32 => Some(Self::GenreAlbums),
            x if x == Self::GenreCover as i32 => Some(Self::GenreCover),
            x if x == Self::GenreCoverNonBlur as i32 => Some(Self::GenreCoverNonBlur),
            _ => None,
        }
    }

    /// Returns the QML role name string corresponding to this role.
    pub const fn role_name(self) -> &'static str {
        match self {
            Self::GenreId => "id",
            Self::GenreName => "name",
            Self::GenreNbTracks => "nb_tracks",
            Self::GenreArtists => "artists",
            Self::GenreTracks => "tracks",
            Self::GenreAlbums => "albums",
            Self::GenreCover => "cover",
            Self::GenreCoverNonBlur => "coverNonBlur",
        }
    }
}

/// Medialibrary parent entity type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown,
    Album,
    Artist,
    Genre,
    Playlist,
    Group,
    Folder,
}

/// Identifier pairing a medialibrary numeric ID with its entity kind (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MLItemId {
    pub id: i64,
    pub kind: VlcMlParentType,
}

impl MLItemId {
    pub const fn new(id: i64, kind: VlcMlParentType) -> Self {
        Self { id, kind }
    }

    pub const fn is_valid(&self) -> bool {
        self.id > 0
    }
}

/// Medialibrary sorting criteria (`vlc_ml_sorting_criteria_t`).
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
    Filename,
    TrackNumber,
    TrackId,
    NbVideo,
    NbAudio,
    NbMedia,
    NbTrack,
    NbAlbum,
}

/// Query parameters passed to medialibrary list/count operations (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub results_per_page: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub search_pattern: Option<String>,
}

/// Genre item stored and exposed by `MLGenreModel` (`MLGenre` / `MLItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLGenre {
    id: MLItemId,
    name: String,
    nb_tracks: u32,
}

impl MLGenre {
    /// Creates a new `MLGenre` with `VlcMlParentType::Genre`.
    pub fn new(id: i64, name: impl Into<String>, nb_tracks: u32) -> Self {
        Self {
            id: MLItemId::new(id, VlcMlParentType::Genre),
            name: name.into(),
            nb_tracks,
        }
    }

    pub const fn get_id(&self) -> MLItemId {
        self.id
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub const fn get_nb_tracks(&self) -> u32 {
        self.nb_tracks
    }
}

/// Medialibrary event kind handled by `MLGenreModel::onVlcMlEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MLEventType {
    GenreAdded,
    GenreUpdated,
    GenreDeleted,
    Other(u32),
}

/// Medialibrary change notification (`MLEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MLEvent {
    pub event_type: MLEventType,
    pub entity_id: i64,
}

impl MLEvent {
    pub const fn new(event_type: MLEventType, entity_id: i64) -> Self {
        Self {
            event_type,
            entity_id,
        }
    }
}

/// Cache action requested in response to an `MLEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MLCacheAction {
    ResetRequested,
    UpdateItem(MLItemId),
    DeleteItem(MLItemId),
    DelegateToBase,
}

/// Typed role data returned by `MLGenreModel::item_role_data` (pure-Rust `QVariant` equivalent).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum RoleValue {
    #[default]
    Null,
    ItemId(MLItemId),
    Text(String),
    Count(u32),
}

impl RoleValue {
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::Null)
    }

    /// Converts the role value into a core `VlcValue`.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Null => VlcValue::Void,
            Self::ItemId(item_id) => VlcValue::Int(item_id.id),
            Self::Text(s) => VlcValue::String(s.clone()),
            Self::Count(n) => VlcValue::Int(i64::from(*n)),
        }
    }
}

/// Read-only medialibrary backend abstraction for `MLGenreModel::Loader`.
pub trait MediaLibraryBackend {
    fn count_genres(&self, query_params: &VlcMlQueryParams) -> usize;
    fn list_genres(&self, query_params: &VlcMlQueryParams) -> Vec<MLGenre>;
    fn get_genre(&self, id: i64) -> Option<MLGenre>;
}

/// Deterministic in-memory medialibrary backend implementing `MediaLibraryBackend`.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    genres: Vec<MLGenre>,
}

impl InMemoryMediaLibrary {
    pub fn new(genres: Vec<MLGenre>) -> Self {
        Self { genres }
    }

    pub fn push(&mut self, genre: MLGenre) {
        self.genres.push(genre);
    }

    fn filtered_and_sorted(&self, query_params: &VlcMlQueryParams) -> Vec<MLGenre> {
        let pattern = query_params
            .search_pattern
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase());

        let mut items: Vec<MLGenre> = self
            .genres
            .iter()
            .filter(|g| match &pattern {
                Some(pat) => g.get_name().to_ascii_lowercase().contains(pat),
                None => true,
            })
            .cloned()
            .collect();

        match query_params.sort {
            VlcMlSortingCriteria::Alpha | VlcMlSortingCriteria::Default => {
                items.sort_by(|a, b| a.get_name().cmp(b.get_name()).then(a.get_id().id.cmp(&b.get_id().id)));
            }
            VlcMlSortingCriteria::NbTrack | VlcMlSortingCriteria::NbMedia => {
                items.sort_by(|a, b| {
                    a.get_nb_tracks()
                        .cmp(&b.get_nb_tracks())
                        .then(a.get_id().id.cmp(&b.get_id().id))
                });
            }
            _ => {
                items.sort_by_key(|g| g.get_id().id);
            }
        }

        if query_params.desc {
            items.reverse();
        }
        items
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn count_genres(&self, query_params: &VlcMlQueryParams) -> usize {
        self.filtered_and_sorted(query_params).len()
    }

    fn list_genres(&self, query_params: &VlcMlQueryParams) -> Vec<MLGenre> {
        let items = self.filtered_and_sorted(query_params);
        let start = usize::try_from(query_params.offset).unwrap_or(usize::MAX);
        if start >= items.len() {
            return Vec::new();
        }
        let iter = items.into_iter().skip(start);
        if query_params.results_per_page == 0 {
            iter.collect()
        } else {
            iter.take(query_params.results_per_page as usize).collect()
        }
    }

    fn get_genre(&self, id: i64) -> Option<MLGenre> {
        self.genres.iter().find(|g| g.get_id().id == id).cloned()
    }
}

/// Loader operation implementation (`MLGenreModel::Loader : MLListCacheLoader::MLOp`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Loader;

impl Loader {
    pub const fn new() -> Self {
        Self
    }

    /// Counts matching genres (`vlc_ml_count_genres`).
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        ml.count_genres(query_params)
    }

    /// Loads matching genres (`vlc_ml_list_genres`).
    pub fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> Vec<MLGenre> {
        ml.list_genres(query_params)
    }

    /// Loads a single genre by `MLItemId` (`vlc_ml_get_genre`).
    ///
    /// Returns `Err(VlcError::InvalidArg(_))` if `item_id.kind != VlcMlParentType::Genre`.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLGenre>> {
        if item_id.kind != VlcMlParentType::Genre {
            return Err(VlcError::InvalidArg(format!(
                "expected VlcMlParentType::Genre, got {:?}",
                item_id.kind
            )));
        }
        Ok(ml.get_genre(item_id.id))
    }
}

/// Cache loader wrapper returned by `MLGenreModel::createMLLoader`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MLListCacheLoader {
    op: Loader,
}

impl MLListCacheLoader {
    pub const fn new(op: Loader) -> Self {
        Self { op }
    }

    pub const fn op(&self) -> &Loader {
        &self.op
    }

    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        self.op.count(ml, query_params)
    }

    pub fn load(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> Vec<MLGenre> {
        self.op.load(ml, query_params)
    }

    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLGenre>> {
        self.op.load_item_by_id(ml, item_id)
    }
}

/// Pure-Rust representation of `MLGenreModel` (`modules/gui/qt/medialibrary/mlgenremodel.hpp`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MLGenreModel {
    m_cover_default: String,
    cover_default_change_count: u64,
}

impl MLGenreModel {
    /// Constructs a new `MLGenreModel` with an empty default cover path.
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs an `MLGenreModel` initialized with a default cover URI/path.
    pub fn with_cover_default(default_cover: impl Into<String>) -> Self {
        Self {
            m_cover_default: default_cover.into(),
            cover_default_change_count: 0,
        }
    }

    /// Returns the QML role-ID-to-name map (`MLGenreModel::roleNames`).
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        Roles::ALL
            .into_iter()
            .map(|r| (r.as_i32(), r.role_name()))
            .collect()
    }

    /// Returns the fallback default cover path (`MLGenreModel::getCoverDefault`).
    pub fn get_cover_default(&self) -> &str {
        &self.m_cover_default
    }

    /// Updates the fallback default cover path (`MLGenreModel::setCoverDefault`).
    ///
    /// Returns `true` and increments the internal change counter if the value changed
    /// (corresponding to emitting `coverDefaultChanged()`).
    pub fn set_cover_default(&mut self, default_cover: impl Into<String>) -> bool {
        let next = default_cover.into();
        if self.m_cover_default == next {
            return false;
        }
        self.m_cover_default = next;
        self.cover_default_change_count = self.cover_default_change_count.saturating_add(1);
        true
    }

    /// Number of times `coverDefaultChanged` was triggered.
    pub const fn cover_default_change_count(&self) -> u64 {
        self.cover_default_change_count
    }

    /// Resolves role data for a genre item (`MLGenreModel::itemRoleData`).
    pub fn item_role_data(&self, item: Option<&MLGenre>, role: i32) -> RoleValue {
        let Some(genre) = item else {
            return RoleValue::Null;
        };

        match Roles::from_i32(role) {
            Some(Roles::GenreId) => RoleValue::ItemId(genre.get_id()),
            Some(Roles::GenreName) => RoleValue::Text(genre.get_name().to_string()),
            Some(Roles::GenreNbTracks) => RoleValue::Count(genre.get_nb_tracks()),
            Some(Roles::GenreCover) => {
                RoleValue::Text(self.get_cover(genre, MLGENREMODEL_COVER_BLUR))
            }
            Some(Roles::GenreCoverNonBlur) => RoleValue::Text(self.get_cover(genre, 0)),
            _ => RoleValue::Null,
        }
    }

    /// Creates a cache loader for genre queries (`MLGenreModel::createMLLoader`).
    pub const fn create_ml_loader(&self) -> MLListCacheLoader {
        MLListCacheLoader::new(Loader::new())
    }

    /// Translates a medialibrary event into a cache update action (`MLGenreModel::onVlcMlEvent`).
    pub const fn on_vlc_ml_event(&self, event: &MLEvent) -> MLCacheAction {
        match event.event_type {
            MLEventType::GenreAdded => MLCacheAction::ResetRequested,
            MLEventType::GenreUpdated => {
                MLCacheAction::UpdateItem(MLItemId::new(event.entity_id, VlcMlParentType::Unknown))
            }
            MLEventType::GenreDeleted => {
                MLCacheAction::DeleteItem(MLItemId::new(event.entity_id, VlcMlParentType::Unknown))
            }
            MLEventType::Other(_) => MLCacheAction::DelegateToBase,
        }
    }

    /// Maps a QML sort field name to `VlcMlSortingCriteria` (`MLGenreModel::nameToCriteria`).
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "name" => VlcMlSortingCriteria::Alpha,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Formats the custom cover URL for a genre (`MLGenreModel::getCover`).
    pub fn get_cover(&self, genre: &MLGenre, blur: i32) -> String {
        format!(
            "image://mlcustomcover/?id={}&type={:?}&width={}&height={}&default={}&countX={}&countY={}&blur={}&split=true",
            genre.get_id().id,
            genre.get_id().kind,
            MLGENREMODEL_COVER_WIDTH,
            MLGENREMODEL_COVER_HEIGHT,
            self.m_cover_default,
            MLGENREMODEL_COVER_COUNTX,
            MLGENREMODEL_COVER_COUNTY,
            blur
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_names_and_enum_round_trip() {
        let model = MLGenreModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 8);
        assert_eq!(Roles::GenreId.as_i32(), QT_USER_ROLE + 1);
        assert_eq!(names.get(&Roles::GenreId.as_i32()), Some(&"id"));
        assert_eq!(names.get(&Roles::GenreName.as_i32()), Some(&"name"));
        assert_eq!(names.get(&Roles::GenreNbTracks.as_i32()), Some(&"nb_tracks"));
        assert_eq!(names.get(&Roles::GenreArtists.as_i32()), Some(&"artists"));
        assert_eq!(names.get(&Roles::GenreTracks.as_i32()), Some(&"tracks"));
        assert_eq!(names.get(&Roles::GenreAlbums.as_i32()), Some(&"albums"));
        assert_eq!(names.get(&Roles::GenreCover.as_i32()), Some(&"cover"));
        assert_eq!(
            names.get(&Roles::GenreCoverNonBlur.as_i32()),
            Some(&"coverNonBlur")
        );

        for role in Roles::ALL {
            assert_eq!(Roles::from_i32(role.as_i32()), Some(role));
        }
        assert_eq!(Roles::from_i32(QT_USER_ROLE), None);
    }

    #[test]
    fn cover_default_and_item_role_data() {
        let mut model = MLGenreModel::new();
        assert_eq!(model.get_cover_default(), "");
        assert!(model.set_cover_default("qrc:///noart.svg"));
        assert_eq!(model.cover_default_change_count(), 1);
        assert!(!model.set_cover_default("qrc:///noart.svg"));
        assert_eq!(model.cover_default_change_count(), 1);

        let genre = MLGenre::new(42, "Synthwave", 17);
        assert_eq!(
            model.item_role_data(Some(&genre), Roles::GenreId.as_i32()),
            RoleValue::ItemId(MLItemId::new(42, VlcMlParentType::Genre))
        );
        assert_eq!(
            model.item_role_data(Some(&genre), Roles::GenreName.as_i32()),
            RoleValue::Text("Synthwave".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&genre), Roles::GenreNbTracks.as_i32()),
            RoleValue::Count(17)
        );

        let blur_cover = model.item_role_data(Some(&genre), Roles::GenreCover.as_i32());
        let plain_cover = model.item_role_data(Some(&genre), Roles::GenreCoverNonBlur.as_i32());
        match (blur_cover, plain_cover) {
            (RoleValue::Text(b), RoleValue::Text(p)) => {
                assert!(b.contains("blur=4"));
                assert!(b.contains("default=qrc:///noart.svg"));
                assert!(p.contains("blur=0"));
            }
            other => panic!("unexpected cover role values: {other:?}"),
        }

        assert_eq!(
            model.item_role_data(None, Roles::GenreName.as_i32()),
            RoleValue::Null
        );
        assert_eq!(
            model.item_role_data(Some(&genre), 9999),
            RoleValue::Null
        );
    }

    #[test]
    fn events_and_sorting_criteria() {
        let model = MLGenreModel::new();
        assert_eq!(model.name_to_criteria("name"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("nb_tracks"),
            VlcMlSortingCriteria::Default
        );

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(MLEventType::GenreAdded, 1)),
            MLCacheAction::ResetRequested
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(MLEventType::GenreUpdated, 7)),
            MLCacheAction::UpdateItem(MLItemId::new(7, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(MLEventType::GenreDeleted, 9)),
            MLCacheAction::DeleteItem(MLItemId::new(9, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::new(MLEventType::Other(100), 9)),
            MLCacheAction::DelegateToBase
        );
    }

    #[test]
    fn loader_queries_and_by_id_validation() {
        let ml = InMemoryMediaLibrary::new(vec![
            MLGenre::new(1, "Rock", 12),
            MLGenre::new(2, "Ambient", 5),
            MLGenre::new(3, "Post-Rock", 8),
        ]);
        let model = MLGenreModel::new();
        let loader = model.create_ml_loader();

        let params = VlcMlQueryParams {
            results_per_page: 2,
            offset: 0,
            sort: VlcMlSortingCriteria::Alpha,
            desc: false,
            search_pattern: Some("rock".to_string()),
        };
        assert_eq!(loader.count(&ml, &params), 2);
        let loaded = loader.load(&ml, &params);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].get_name(), "Post-Rock");
        assert_eq!(loaded[1].get_name(), "Rock");

        let by_id = loader
            .load_item_by_id(&ml, MLItemId::new(2, VlcMlParentType::Genre))
            .expect("valid genre kind");
        assert_eq!(by_id.as_ref().map(MLGenre::get_name), Some("Ambient"));

        let missing = loader
            .load_item_by_id(&ml, MLItemId::new(999, VlcMlParentType::Genre))
            .expect("valid kind, missing id");
        assert!(missing.is_none());

        let wrong_kind = loader.load_item_by_id(&ml, MLItemId::new(2, VlcMlParentType::Album));
        assert!(matches!(wrong_kind, Err(VlcError::InvalidArg(_))));
    }
}
