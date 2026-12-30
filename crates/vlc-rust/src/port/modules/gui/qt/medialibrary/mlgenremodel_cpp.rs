//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlgenremodel.cpp`
//! (and declarations from `modules/gui/qt/medialibrary/mlgenremodel.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later), with media library header interfaces licensed under
//!   LGPL-2.1-or-later.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// NOTE: Multiplied by 3 in upstream VLC to cover most DPI settings.
pub const MLGENREMODEL_COVER_WIDTH: i32 = 260 * 3;
/// NOTE: Multiplied by 3 in upstream VLC to cover most DPI settings.
pub const MLGENREMODEL_COVER_HEIGHT: i32 = 130 * 3;

pub const MLGENREMODEL_COVER_COUNTX: i32 = 4;
pub const MLGENREMODEL_COVER_COUNTY: i32 = 2;

pub const MLGENREMODEL_COVER_BLUR: i32 = 4;

/// Invalid item identifier sentinel (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEMID_ID: i64 = 0;

/// Base value for `Qt::UserRole` (`0x0100`).
pub const QT_USER_ROLE: i32 = 0x0100;

/// Media library parent entity type (`enum vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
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

impl VlcMlParentType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn as_str(self) -> &'static str {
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

/// Media library sorting criteria (`enum vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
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

/// Media library item identifier (`MLItemId`).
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
}

impl fmt::Display for MLItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} - {}", self.parent_type.as_str(), self.id)
    }
}

/// Generic query parameters for media library requests (`vlc_ml_query_params_t`).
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

/// Raw C-struct equivalent of `vlc_ml_genre_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: String,
    pub nb_tracks: usize,
    pub is_favorite: bool,
}

/// Media library genre item (`MLGenre`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MLGenre {
    id: MLItemId,
    name: String,
    nb_tracks: u32,
}

impl MLGenre {
    pub fn from_vlc_genre(data: &VlcMlGenre) -> Self {
        let nb_tracks = u32::try_from(data.nb_tracks).unwrap_or(u32::MAX);
        Self {
            id: MLItemId::new(data.id, VlcMlParentType::Genre),
            name: data.name.clone(),
            nb_tracks,
        }
    }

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

/// Qt item data roles exposed by `MLGenreModel` (`MLGenreModel::Roles`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(i32)]
pub enum GenreRole {
    GenreId = QT_USER_ROLE + 1,
    GenreName = QT_USER_ROLE + 2,
    GenreNbTracks = QT_USER_ROLE + 3,
    GenreArtists = QT_USER_ROLE + 4,
    GenreTracks = QT_USER_ROLE + 5,
    GenreAlbums = QT_USER_ROLE + 6,
    GenreCover = QT_USER_ROLE + 7,
    GenreCoverNonBlur = QT_USER_ROLE + 8,
}

impl GenreRole {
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

    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(role: i32) -> Option<Self> {
        const GENRE_ID: i32 = GenreRole::GenreId as i32;
        const GENRE_NAME: i32 = GenreRole::GenreName as i32;
        const GENRE_NB_TRACKS: i32 = GenreRole::GenreNbTracks as i32;
        const GENRE_ARTISTS: i32 = GenreRole::GenreArtists as i32;
        const GENRE_TRACKS: i32 = GenreRole::GenreTracks as i32;
        const GENRE_ALBUMS: i32 = GenreRole::GenreAlbums as i32;
        const GENRE_COVER: i32 = GenreRole::GenreCover as i32;
        const GENRE_COVER_NON_BLUR: i32 = GenreRole::GenreCoverNonBlur as i32;

        match role {
            GENRE_ID => Some(Self::GenreId),
            GENRE_NAME => Some(Self::GenreName),
            GENRE_NB_TRACKS => Some(Self::GenreNbTracks),
            GENRE_ARTISTS => Some(Self::GenreArtists),
            GENRE_TRACKS => Some(Self::GenreTracks),
            GENRE_ALBUMS => Some(Self::GenreAlbums),
            GENRE_COVER => Some(Self::GenreCover),
            GENRE_COVER_NON_BLUR => Some(Self::GenreCoverNonBlur),
            _ => None,
        }
    }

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

/// Typed return value corresponding to `QVariant` from `MLGenreModel::itemRoleData`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum GenreRoleValue {
    #[default]
    Empty,
    ItemId(MLItemId),
    Text(String),
    Count(u32),
}

impl GenreRoleValue {
    pub const fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Converts to `crate::prelude::VlcValue` for core VLC interoperability.
    pub fn to_vlc_value(&self) -> VlcValue {
        match self {
            Self::Empty => VlcValue::Void,
            Self::ItemId(item_id) => VlcValue::Int(item_id.id),
            Self::Text(text) => VlcValue::String(text.clone()),
            Self::Count(count) => VlcValue::Int(i64::from(*count)),
        }
    }
}

/// Media library event types relevant to `MLGenreModel` (`enum vlc_ml_event_type`).
pub const VLC_ML_EVENT_GENRE_ADDED: i32 = 15;
pub const VLC_ML_EVENT_GENRE_UPDATED: i32 = 16;
pub const VLC_ML_EVENT_GENRE_DELETED: i32 = 17;

/// Owned media library event (`MLEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MLEvent {
    GenreAdded { entity_id: i64 },
    GenreUpdated { entity_id: i64 },
    GenreDeleted { entity_id: i64 },
    Other { event_type: i32, entity_id: i64 },
}

impl MLEvent {
    pub const fn event_type(&self) -> i32 {
        match self {
            Self::GenreAdded { .. } => VLC_ML_EVENT_GENRE_ADDED,
            Self::GenreUpdated { .. } => VLC_ML_EVENT_GENRE_UPDATED,
            Self::GenreDeleted { .. } => VLC_ML_EVENT_GENRE_DELETED,
            Self::Other { event_type, .. } => *event_type,
        }
    }
}

/// Outcome produced by `MLGenreModel::on_vlc_ml_event`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlEventOutcome {
    ResetRequested,
    UpdateItemInCache(MLItemId),
    DeleteItemInCache(MLItemId),
    ForwardedToBase(i32),
}

/// Abstract media library backend corresponding to `vlc_medialibrary_t` genre queries.
pub trait MediaLibraryBackend {
    fn count_genres(&self, query_params: &VlcMlQueryParams) -> usize;
    fn list_genres(&self, query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlGenre>>;
    fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre>;
}

/// Cache loader corresponding to `MLGenreModel::Loader` (`MLListCacheLoader::MLOp`).
#[derive(Debug, Clone, Default)]
pub struct MLGenreLoader {
    default_parent_id: MLItemId,
}

impl MLGenreLoader {
    pub const fn new(parent_id: MLItemId) -> Self {
        Self {
            default_parent_id: parent_id,
        }
    }

    pub const fn parent_id(&self) -> MLItemId {
        self.default_parent_id
    }

    /// Mirrors `MLGenreModel::Loader::count`.
    pub fn count(&self, ml: &dyn MediaLibraryBackend, query_params: &VlcMlQueryParams) -> usize {
        ml.count_genres(query_params)
    }

    /// Mirrors `MLGenreModel::Loader::load`.
    pub fn load(
        &self,
        ml: &dyn MediaLibraryBackend,
        query_params: &VlcMlQueryParams,
    ) -> Vec<MLGenre> {
        let Some(genre_list) = ml.list_genres(query_params) else {
            return Vec::new();
        };

        genre_list.iter().map(MLGenre::from_vlc_genre).collect()
    }

    /// Mirrors `MLGenreModel::Loader::loadItemById`.
    ///
    /// Upstream asserts `itemId.type == VLC_ML_PARENT_GENRE`; in safe Rust this validates
    /// the parent type and returns `Err(VlcError::InvalidArg(...))` if mismatched.
    pub fn load_item_by_id(
        &self,
        ml: &dyn MediaLibraryBackend,
        item_id: MLItemId,
    ) -> VlcResult<Option<MLGenre>> {
        if item_id.parent_type != VlcMlParentType::Genre {
            return Err(VlcError::InvalidArg(format!(
                "expected VLC_ML_PARENT_GENRE item id, got {:?}",
                item_id.parent_type
            )));
        }

        Ok(ml
            .get_genre(item_id.id)
            .as_ref()
            .map(MLGenre::from_vlc_genre))
    }
}

/// Pure-Rust port of `MLGenreModel` (`modules/gui/qt/medialibrary/mlgenremodel.cpp`).
#[derive(Debug, Clone, Default)]
pub struct MLGenreModel {
    parent_id: MLItemId,
    cover_default: String,
    cover_default_changed_count: u64,
    reset_requested_count: u64,
    cached_genres: Vec<MLGenre>,
    pending_cache_updates: Vec<MLItemId>,
    forwarded_base_events: Vec<i32>,
}

impl MLGenreModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn parent_id(&self) -> MLItemId {
        self.parent_id
    }

    pub fn set_parent_id(&mut self, parent_id: MLItemId) {
        self.parent_id = parent_id;
    }

    pub fn cached_genres(&self) -> &[MLGenre] {
        &self.cached_genres
    }

    pub fn set_cached_genres(&mut self, genres: Vec<MLGenre>) {
        self.cached_genres = genres;
    }

    pub const fn cover_default_changed_count(&self) -> u64 {
        self.cover_default_changed_count
    }

    pub const fn reset_requested_count(&self) -> u64 {
        self.reset_requested_count
    }

    pub fn pending_cache_updates(&self) -> &[MLItemId] {
        &self.pending_cache_updates
    }

    pub fn forwarded_base_events(&self) -> &[i32] {
        &self.forwarded_base_events
    }

    /// Mirrors `MLGenreModel::itemRoleData(const MLItem *item, int role) const`.
    pub fn item_role_data(&self, item: Option<&MLGenre>, role: i32) -> GenreRoleValue {
        let Some(ml_genre) = item else {
            return GenreRoleValue::Empty;
        };

        match GenreRole::from_i32(role) {
            Some(GenreRole::GenreId) => GenreRoleValue::ItemId(ml_genre.get_id()),
            Some(GenreRole::GenreName) => GenreRoleValue::Text(ml_genre.get_name().to_string()),
            Some(GenreRole::GenreNbTracks) => GenreRoleValue::Count(ml_genre.get_nb_tracks()),
            Some(GenreRole::GenreCover) => {
                GenreRoleValue::Text(self.get_cover(ml_genre, MLGENREMODEL_COVER_BLUR))
            }
            Some(GenreRole::GenreCoverNonBlur) => GenreRoleValue::Text(self.get_cover(ml_genre, 0)),
            _ => GenreRoleValue::Empty,
        }
    }

    /// Mirrors `MLGenreModel::roleNames() const`.
    pub fn role_names(&self) -> HashMap<i32, &'static str> {
        GenreRole::ALL
            .iter()
            .map(|&role| (role.as_i32(), role.role_name()))
            .collect()
    }

    /// Mirrors `MLGenreModel::getCoverDefault() const`.
    pub fn get_cover_default(&self) -> &str {
        &self.cover_default
    }

    /// Mirrors `MLGenreModel::setCoverDefault(const QString& defaultCover)`.
    ///
    /// Returns `true` if `cover_default` changed and `coverDefaultChanged` was emitted.
    pub fn set_cover_default(&mut self, default_cover: impl Into<String>) -> bool {
        let next = default_cover.into();
        if self.cover_default == next {
            return false;
        }
        self.cover_default = next;
        self.cover_default_changed_count = self.cover_default_changed_count.saturating_add(1);
        true
    }

    /// Mirrors `MLGenreModel::onVlcMlEvent(const MLEvent &event)`.
    pub fn on_vlc_ml_event(&mut self, event: &MLEvent) -> MlEventOutcome {
        match event {
            MLEvent::GenreAdded { .. } => {
                self.reset_requested_count = self.reset_requested_count.saturating_add(1);
                MlEventOutcome::ResetRequested
            }
            MLEvent::GenreUpdated { entity_id } => {
                let item_id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.update_item_in_cache(item_id);
                MlEventOutcome::UpdateItemInCache(item_id)
            }
            MLEvent::GenreDeleted { entity_id } => {
                let item_id = MLItemId::new(*entity_id, VlcMlParentType::Unknown);
                self.delete_item_in_cache(item_id);
                MlEventOutcome::DeleteItemInCache(item_id)
            }
            MLEvent::Other { event_type, .. } => {
                self.forwarded_base_events.push(*event_type);
                MlEventOutcome::ForwardedToBase(*event_type)
            }
        }
    }

    /// Mirrors `MLGenreModel::nameToCriteria(QByteArray name) const`.
    pub fn name_to_criteria(&self, name: &str) -> VlcMlSortingCriteria {
        match name {
            "name" => VlcMlSortingCriteria::Alpha,
            _ => VlcMlSortingCriteria::Default,
        }
    }

    /// Mirrors `MLGenreModel::getCover(const MLGenre *genre, int blur) const`.
    pub fn get_cover(&self, genre: &MLGenre, blur: i32) -> String {
        custom_cover_url(
            genre.get_id(),
            MLGENREMODEL_COVER_WIDTH,
            MLGENREMODEL_COVER_HEIGHT,
            &self.cover_default,
            MLGENREMODEL_COVER_COUNTX,
            MLGENREMODEL_COVER_COUNTY,
            blur,
            true,
        )
    }

    /// Mirrors `MLGenreModel::createMLLoader() const`.
    pub const fn create_ml_loader(&self) -> MLGenreLoader {
        MLGenreLoader::new(self.parent_id)
    }

    fn update_item_in_cache(&mut self, item_id: MLItemId) {
        self.pending_cache_updates.push(item_id);
    }

    fn delete_item_in_cache(&mut self, item_id: MLItemId) {
        self.cached_genres.retain(|genre| genre.get_id().id != item_id.id);
    }
}

/// Formats `image://mlcustomcover?...` matching `MLCustomCover::url`.
#[allow(clippy::too_many_arguments)]
pub fn custom_cover_url(
    parent_id: MLItemId,
    width: i32,
    height: i32,
    default_cover: &str,
    count_x: i32,
    count_y: i32,
    blur: i32,
    split_duplicate: bool,
) -> String {
    let split = i32::from(split_duplicate);
    let encoded_default = percent_encode_query_value(default_cover);
    format!(
        "image://mlcustomcover?id={}&type={}&width={}&height={}&countX={}&countY={}&blur={}&split={}&default_cover={}",
        parent_id.id,
        parent_id.parent_type.as_i32(),
        width,
        height,
        count_x,
        count_y,
        blur,
        split,
        encoded_default,
    )
}

fn percent_encode_query_value(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMediaLibrary {
        genres: Option<Vec<VlcMlGenre>>,
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn count_genres(&self, _query_params: &VlcMlQueryParams) -> usize {
            self.genres.as_ref().map_or(0, Vec::len)
        }

        fn list_genres(&self, _query_params: &VlcMlQueryParams) -> Option<Vec<VlcMlGenre>> {
            self.genres.clone()
        }

        fn get_genre(&self, genre_id: i64) -> Option<VlcMlGenre> {
            self.genres
                .as_ref()?
                .iter()
                .find(|g| g.id == genre_id)
                .cloned()
        }
    }

    #[test]
    fn constants_and_role_names_match_upstream() {
        assert_eq!(MLGENREMODEL_COVER_WIDTH, 780);
        assert_eq!(MLGENREMODEL_COVER_HEIGHT, 390);
        assert_eq!(MLGENREMODEL_COVER_COUNTX, 4);
        assert_eq!(MLGENREMODEL_COVER_COUNTY, 2);
        assert_eq!(MLGENREMODEL_COVER_BLUR, 4);

        let model = MLGenreModel::new();
        let names = model.role_names();
        assert_eq!(names.len(), 8);
        assert_eq!(names.get(&GenreRole::GenreId.as_i32()), Some(&"id"));
        assert_eq!(names.get(&GenreRole::GenreName.as_i32()), Some(&"name"));
        assert_eq!(
            names.get(&GenreRole::GenreNbTracks.as_i32()),
            Some(&"nb_tracks")
        );
        assert_eq!(
            names.get(&GenreRole::GenreArtists.as_i32()),
            Some(&"artists")
        );
        assert_eq!(names.get(&GenreRole::GenreTracks.as_i32()), Some(&"tracks"));
        assert_eq!(names.get(&GenreRole::GenreAlbums.as_i32()), Some(&"albums"));
        assert_eq!(names.get(&GenreRole::GenreCover.as_i32()), Some(&"cover"));
        assert_eq!(
            names.get(&GenreRole::GenreCoverNonBlur.as_i32()),
            Some(&"coverNonBlur")
        );
    }

    #[test]
    fn item_role_data_and_cover_default_behavior() {
        let mut model = MLGenreModel::new();
        assert_eq!(model.get_cover_default(), "");
        assert!(!model.set_cover_default(""));
        assert_eq!(model.cover_default_changed_count(), 0);

        assert!(model.set_cover_default(":/noart_genre.svg"));
        assert_eq!(model.get_cover_default(), ":/noart_genre.svg");
        assert_eq!(model.cover_default_changed_count(), 1);
        assert!(!model.set_cover_default(":/noart_genre.svg"));
        assert_eq!(model.cover_default_changed_count(), 1);

        let genre = MLGenre::new(42, "Jazz", 17);
        assert_eq!(
            model.item_role_data(None, GenreRole::GenreId.as_i32()),
            GenreRoleValue::Empty
        );
        assert_eq!(
            model.item_role_data(Some(&genre), GenreRole::GenreId.as_i32()),
            GenreRoleValue::ItemId(MLItemId::new(42, VlcMlParentType::Genre))
        );
        assert_eq!(
            model.item_role_data(Some(&genre), GenreRole::GenreName.as_i32()),
            GenreRoleValue::Text("Jazz".to_string())
        );
        assert_eq!(
            model.item_role_data(Some(&genre), GenreRole::GenreNbTracks.as_i32()),
            GenreRoleValue::Count(17)
        );
        assert_eq!(
            model.item_role_data(Some(&genre), GenreRole::GenreArtists.as_i32()),
            GenreRoleValue::Empty
        );

        let blurred = model.item_role_data(Some(&genre), GenreRole::GenreCover.as_i32());
        let non_blurred =
            model.item_role_data(Some(&genre), GenreRole::GenreCoverNonBlur.as_i32());
        assert_eq!(
            blurred,
            GenreRoleValue::Text(
                "image://mlcustomcover?id=42&type=4&width=780&height=390&countX=4&countY=2&blur=4&split=1&default_cover=%3A%2Fnoart_genre.svg".to_string()
            )
        );
        assert_eq!(
            non_blurred,
            GenreRoleValue::Text(
                "image://mlcustomcover?id=42&type=4&width=780&height=390&countX=4&countY=2&blur=0&split=1&default_cover=%3A%2Fnoart_genre.svg".to_string()
            )
        );
    }

    #[test]
    fn name_to_criteria_and_ml_event_dispatch() {
        let mut model = MLGenreModel::new();
        assert_eq!(model.name_to_criteria("name"), VlcMlSortingCriteria::Alpha);
        assert_eq!(
            model.name_to_criteria("nb_tracks"),
            VlcMlSortingCriteria::Default
        );
        assert_eq!(model.name_to_criteria(""), VlcMlSortingCriteria::Default);

        model.set_cached_genres(vec![
            MLGenre::new(10, "Rock", 5),
            MLGenre::new(20, "Ambient", 3),
        ]);

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::GenreAdded { entity_id: 30 }),
            MlEventOutcome::ResetRequested
        );
        assert_eq!(model.reset_requested_count(), 1);

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::GenreUpdated { entity_id: 10 }),
            MlEventOutcome::UpdateItemInCache(MLItemId::new(10, VlcMlParentType::Unknown))
        );
        assert_eq!(
            model.pending_cache_updates(),
            &[MLItemId::new(10, VlcMlParentType::Unknown)]
        );

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::GenreDeleted { entity_id: 10 }),
            MlEventOutcome::DeleteItemInCache(MLItemId::new(10, VlcMlParentType::Unknown))
        );
        assert_eq!(model.cached_genres().len(), 1);
        assert_eq!(model.cached_genres()[0].get_id().id, 20);

        assert_eq!(
            model.on_vlc_ml_event(&MLEvent::Other {
                event_type: 99,
                entity_id: 1
            }),
            MlEventOutcome::ForwardedToBase(99)
        );
        assert_eq!(model.forwarded_base_events(), &[99]);
    }

    #[test]
    fn loader_count_load_and_load_item_by_id() {
        let model = MLGenreModel::new();
        let loader = model.create_ml_loader();
        let params = VlcMlQueryParams::default();

        let empty_ml = MockMediaLibrary { genres: None };
        assert_eq!(loader.count(&empty_ml, &params), 0);
        assert!(loader.load(&empty_ml, &params).is_empty());

        let ml = MockMediaLibrary {
            genres: Some(vec![
                VlcMlGenre {
                    id: 7,
                    name: "Classical".to_string(),
                    nb_tracks: 42,
                    is_favorite: true,
                },
                VlcMlGenre {
                    id: 8,
                    name: "Electronic".to_string(),
                    nb_tracks: 12,
                    is_favorite: false,
                },
            ]),
        };

        assert_eq!(loader.count(&ml, &params), 2);
        let loaded = loader.load(&ml, &params);
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].get_id(), MLItemId::new(7, VlcMlParentType::Genre));
        assert_eq!(loaded[0].get_name(), "Classical");
        assert_eq!(loaded[0].get_nb_tracks(), 42);

        let by_id = loader
            .load_item_by_id(&ml, MLItemId::new(8, VlcMlParentType::Genre))
            .expect("valid genre parent type");
        assert_eq!(by_id.as_ref().map(MLGenre::get_name), Some("Electronic"));

        let missing = loader
            .load_item_by_id(&ml, MLItemId::new(999, VlcMlParentType::Genre))
            .expect("valid genre parent type");
        assert!(missing.is_none());

        let wrong_parent = loader.load_item_by_id(&ml, MLItemId::new(7, VlcMlParentType::Album));
        assert!(matches!(wrong_parent, Err(VlcError::InvalidArg(_))));
    }
}
