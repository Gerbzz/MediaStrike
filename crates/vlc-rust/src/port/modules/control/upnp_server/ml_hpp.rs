//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/ml.hpp`
//! (C++ media library API wrapper for the UPnP server).
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/ml.hpp`
//! - Copyright © 2021 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::prelude::*;

/// Sorting criteria for media library queries (`vlc_ml_sorting_criteria_t`).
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

/// Playlist media composition filter (`vlc_ml_playlist_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlPlaylistType {
    #[default]
    All,
    Audio,
    Video,
    AudioOnly,
    VideoOnly,
}

/// Media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Generic parameter set for media library queries (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub pattern: Option<Cow<'static, str>>,
    pub nb_results: u32,
    pub offset: u32,
    pub sort: VlcMlSortingCriteria,
    pub desc: bool,
    pub favorite_only: bool,
    pub public_only: bool,
}

impl VlcMlQueryParams {
    /// Creates default query parameters (`vlc_ml_query_params_create()`).
    pub const fn create() -> Self {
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

/// Pre-configured query parameters matching only public media (`PUBLIC_ONLY_QP`).
pub const PUBLIC_ONLY_QP: VlcMlQueryParams = VlcMlQueryParams {
    pattern: None,
    nb_results: 0,
    offset: 0,
    sort: VlcMlSortingCriteria::Default,
    desc: false,
    favorite_only: false,
    public_only: true,
};

/// Single-entity lookup query kinds (`enum vlc_ml_get_queries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlGetQuery {
    Media,
    MediaByMrl,
    InputItem,
    InputItemByMrl,
    Album,
    Artist,
    Genre,
    Show,
    Playlist,
    Group,
    Folder,
}

/// List and count query kinds (`enum vlc_ml_list_queries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlListQuery {
    ListMedia,
    CountMedia,
    ListVideos,
    CountVideos,
    ListMovies,
    CountMovies,
    ListAudios,
    CountAudios,
    ListAlbums,
    CountAlbums,
    ListGenres,
    CountGenres,
    ListArtists,
    CountArtists,
    ListShows,
    CountShows,
    ListGroups,
    CountGroups,
    ListPlaylists,
    CountPlaylists,
    ListEntryPoints,
    CountEntryPoints,
    ListFolders,
    CountFolders,
    ListAlbumTracks,
    CountAlbumTracks,
    ListAlbumArtists,
    CountAlbumArtists,
    ListArtistAlbums,
    CountArtistAlbums,
    ListArtistTracks,
    CountArtistTracks,
    ListGenreArtists,
    CountGenreArtists,
    ListGenreTracks,
    CountGenreTracks,
    ListGenreAlbums,
    CountGenreAlbums,
    ListPlaylistMedia,
    CountPlaylistMedia,
    ListSubfolders,
    CountSubfolders,
    ListFolderMedia,
    CountFolderMedia,
}

/// Extra positional argument passed to `vlc_ml_list` depending on the query.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcMlListArg {
    None,
    Id(i64),
    IncludeAll(bool),
    ListBanned(bool),
    PlaylistType(VlcMlPlaylistType),
}

/// Media item metadata (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub year: i32,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub is_favorite: bool,
    pub is_public: bool,
}

/// Album metadata (`vlc_ml_album_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub year: u32,
    pub is_favorite: bool,
}

/// Playlist metadata (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlPlaylist {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub artwork_mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

/// Artist metadata (`vlc_ml_artist_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

/// Genre metadata (`vlc_ml_genre_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: Option<String>,
    pub nb_tracks: usize,
    pub is_favorite: bool,
}

/// Folder metadata (`vlc_ml_folder_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

/// Polymorphic return type from `MediaLibraryBackend::get`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEntity {
    Media(VlcMlMedia),
    Album(VlcMlAlbum),
    Playlist(VlcMlPlaylist),
    Artist(VlcMlArtist),
    Genre(VlcMlGenre),
    Folder(VlcMlFolder),
}

/// Polymorphic list return type from `MediaLibraryBackend::list`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlcMlEntityList {
    Media(Vec<VlcMlMedia>),
    Albums(Vec<VlcMlAlbum>),
    Playlists(Vec<VlcMlPlaylist>),
    Artists(Vec<VlcMlArtist>),
    Genres(Vec<VlcMlGenre>),
    Folders(Vec<VlcMlFolder>),
}

/// Safe backend abstraction replacing raw `vlc_medialibrary_t *` queries.
pub trait MediaLibraryBackend: Send + Sync {
    /// Mirrors `vlc_ml_get(ml, query, id)`.
    fn get(&self, query: VlcMlGetQuery, id: i64) -> Option<VlcMlEntity>;

    /// Mirrors `vlc_ml_list(ml, count_query, params, ...)` returning a count.
    fn count(
        &self,
        query: VlcMlListQuery,
        params: &VlcMlQueryParams,
        arg: VlcMlListArg,
    ) -> VlcResult<usize>;

    /// Mirrors `vlc_ml_list(ml, list_query, params, ...)` returning a typed list.
    fn list(
        &self,
        query: VlcMlListQuery,
        params: &VlcMlQueryParams,
        arg: VlcMlListArg,
    ) -> VlcResult<VlcMlEntityList>;
}

/// Context passed into UPnP media library wrappers (`ml::MediaLibraryContext`).
#[derive(Clone)]
pub struct MediaLibraryContext {
    pub handle: Arc<dyn MediaLibraryBackend>,
    pub share_private_media: bool,
}

impl MediaLibraryContext {
    /// Constructs a new `MediaLibraryContext`.
    pub fn new(handle: Arc<dyn MediaLibraryBackend>, share_private_media: bool) -> Self {
        Self {
            handle,
            share_private_media,
        }
    }
}

impl fmt::Debug for MediaLibraryContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaLibraryContext")
            .field("share_private_media", &self.share_private_media)
            .finish_non_exhaustive()
    }
}

/// Errors raised by `ml::Object::get` (`ml::errors`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlError {
    /// Attempted to access a private element when `share_private_media` is false.
    ForbiddenAccess,
    /// Requested entity ID does not exist in the media library.
    UnknownObject,
}

impl MlError {
    /// C++ `std::exception::what()` message string.
    pub const fn what(self) -> &'static str {
        match self {
            Self::ForbiddenAccess => "Private element",
            Self::UnknownObject => "Unknown element",
        }
    }
}

impl fmt::Display for MlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.what())
    }
}

impl std::error::Error for MlError {}

impl From<MlError> for VlcError {
    fn from(err: MlError) -> Self {
        match err {
            MlError::ForbiddenAccess => VlcError::Generic(err.what().to_owned()),
            MlError::UnknownObject => VlcError::NotFound(err.what().to_owned()),
        }
    }
}

/// Trait implemented by media library object types that support privacy checks
/// (`is_ml_object_private`) and typed lookup (`ml::Object`).
pub trait MlObjectModel: Sized {
    const GET_QUERY: VlcMlGetQuery;

    /// Returns `true` if this object has no public visibility in `ml`.
    fn is_private(&self, ml: &MediaLibraryContext) -> bool;

    /// Extracts `Self` from a polymorphic [`VlcMlEntity`].
    fn from_entity(entity: VlcMlEntity) -> Option<Self>;
}

/// Free-function helper mirroring `ml::is_ml_object_private(ml, obj)`.
pub fn is_ml_object_private<T: MlObjectModel>(ml: &MediaLibraryContext, obj: &T) -> bool {
    obj.is_private(ml)
}

fn count_public_children(
    ml: &MediaLibraryContext,
    count_query: VlcMlListQuery,
    parent_id: i64,
) -> usize {
    ml.handle
        .count(count_query, &PUBLIC_ONLY_QP, VlcMlListArg::Id(parent_id))
        .unwrap_or(0)
}

impl MlObjectModel for VlcMlMedia {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Media;

    fn is_private(&self, _ml: &MediaLibraryContext) -> bool {
        !self.is_public
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Media(m) => Some(m),
            _ => None,
        }
    }
}

impl MlObjectModel for VlcMlAlbum {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Album;

    fn is_private(&self, ml: &MediaLibraryContext) -> bool {
        count_public_children(ml, VlcMlListQuery::CountAlbumTracks, self.id) == 0
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Album(a) => Some(a),
            _ => None,
        }
    }
}

impl MlObjectModel for VlcMlPlaylist {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Playlist;

    fn is_private(&self, ml: &MediaLibraryContext) -> bool {
        count_public_children(ml, VlcMlListQuery::CountPlaylistMedia, self.id) == 0
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Playlist(p) => Some(p),
            _ => None,
        }
    }
}

impl MlObjectModel for VlcMlArtist {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Artist;

    fn is_private(&self, ml: &MediaLibraryContext) -> bool {
        count_public_children(ml, VlcMlListQuery::CountArtistTracks, self.id) == 0
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Artist(a) => Some(a),
            _ => None,
        }
    }
}

impl MlObjectModel for VlcMlGenre {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Genre;

    fn is_private(&self, ml: &MediaLibraryContext) -> bool {
        count_public_children(ml, VlcMlListQuery::CountGenreTracks, self.id) == 0
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Genre(g) => Some(g),
            _ => None,
        }
    }
}

impl MlObjectModel for VlcMlFolder {
    const GET_QUERY: VlcMlGetQuery = VlcMlGetQuery::Folder;

    fn is_private(&self, ml: &MediaLibraryContext) -> bool {
        count_public_children(ml, VlcMlListQuery::CountFolderMedia, self.id) == 0
    }

    fn from_entity(entity: VlcMlEntity) -> Option<Self> {
        match entity {
            VlcMlEntity::Folder(f) => Some(f),
            _ => None,
        }
    }
}

/// Typed single-object fetcher mirroring `template <MLObject, GetQuery> struct Object`.
pub struct Object<T: MlObjectModel>(PhantomData<T>);

impl<T: MlObjectModel> Object<T> {
    /// Fetches an entity by `id`, enforcing `share_private_media` visibility.
    pub fn get(ml: &MediaLibraryContext, id: i64) -> Result<T, MlError> {
        let entity = ml.handle.get(T::GET_QUERY, id).ok_or(MlError::UnknownObject)?;
        let obj = T::from_entity(entity).ok_or(MlError::UnknownObject)?;
        if !ml.share_private_media && is_ml_object_private(ml, &obj) {
            return Err(MlError::ForbiddenAccess);
        }
        Ok(obj)
    }
}

pub type Media = Object<VlcMlMedia>;
pub type Album = Object<VlcMlAlbum>;
pub type Playlist = Object<VlcMlPlaylist>;
pub type Artist = Object<VlcMlArtist>;
pub type Genre = Object<VlcMlGenre>;
pub type Folder = Object<VlcMlFolder>;

/// Descriptor trait mapping a list wrapper to its element type, query constants,
/// and parent `Object` type (`template <ListType, ListQuery, CountQuery, Object> struct List`).
pub trait MlListDescriptor {
    type Item;
    type Parent: MlObjectModel;

    const LIST_QUERY: VlcMlListQuery;
    const COUNT_QUERY: VlcMlListQuery;

    fn extract_list(list: VlcMlEntityList) -> Option<Vec<Self::Item>>;
}

fn resolve_list_arg(query: VlcMlListQuery, id: Option<i64>) -> VlcMlListArg {
    if let Some(id) = id {
        VlcMlListArg::Id(id)
    } else if matches!(
        query,
        VlcMlListQuery::ListArtists | VlcMlListQuery::CountArtists
    ) {
        VlcMlListArg::IncludeAll(false)
    } else if matches!(
        query,
        VlcMlListQuery::ListEntryPoints | VlcMlListQuery::CountEntryPoints
    ) {
        VlcMlListArg::ListBanned(false)
    } else if matches!(
        query,
        VlcMlListQuery::ListPlaylists | VlcMlListQuery::CountPlaylists
    ) {
        VlcMlListArg::PlaylistType(VlcMlPlaylistType::All)
    } else {
        VlcMlListArg::None
    }
}

/// Typed list/count helper mirroring `ml::List<ListType, ListQuery, CountQuery, Object>`.
pub struct List<D: MlListDescriptor>(PhantomData<D>);

impl<D: MlListDescriptor> List<D> {
    /// Returns the number of matching items, or `0` on failure (`noexcept`).
    pub fn count(ml: &MediaLibraryContext, id: Option<i64>) -> usize {
        let mut params = VlcMlQueryParams::create();
        params.public_only = !ml.share_private_media;

        let arg = resolve_list_arg(D::COUNT_QUERY, id);
        ml.handle.count(D::COUNT_QUERY, &params, arg).unwrap_or(0)
    }

    /// Lists matching items using `params` (with `public_only` enforced from `ml`).
    pub fn list(
        ml: &MediaLibraryContext,
        params: &VlcMlQueryParams,
        id: Option<i64>,
    ) -> Option<Vec<D::Item>> {
        let mut extra_params = params.clone();
        extra_params.public_only = !ml.share_private_media;

        let arg = resolve_list_arg(D::LIST_QUERY, id);
        ml.handle
            .list(D::LIST_QUERY, &extra_params, arg)
            .ok()
            .and_then(D::extract_list)
    }

    /// Fetches the parent object (`List : Object` inheritance in C++).
    pub fn get(ml: &MediaLibraryContext, id: i64) -> Result<D::Parent, MlError> {
        Object::<D::Parent>::get(ml, id)
    }
}

fn extract_media_list(list: VlcMlEntityList) -> Option<Vec<VlcMlMedia>> {
    match list {
        VlcMlEntityList::Media(v) => Some(v),
        _ => None,
    }
}

fn extract_album_list(list: VlcMlEntityList) -> Option<Vec<VlcMlAlbum>> {
    match list {
        VlcMlEntityList::Albums(v) => Some(v),
        _ => None,
    }
}

fn extract_playlist_list(list: VlcMlEntityList) -> Option<Vec<VlcMlPlaylist>> {
    match list {
        VlcMlEntityList::Playlists(v) => Some(v),
        _ => None,
    }
}

fn extract_artist_list(list: VlcMlEntityList) -> Option<Vec<VlcMlArtist>> {
    match list {
        VlcMlEntityList::Artists(v) => Some(v),
        _ => None,
    }
}

fn extract_genre_list(list: VlcMlEntityList) -> Option<Vec<VlcMlGenre>> {
    match list {
        VlcMlEntityList::Genres(v) => Some(v),
        _ => None,
    }
}

fn extract_folder_list(list: VlcMlEntityList) -> Option<Vec<VlcMlFolder>> {
    match list {
        VlcMlEntityList::Folders(v) => Some(v),
        _ => None,
    }
}

macro_rules! define_list_descriptor {
    ($vis:vis $desc:ident, $alias:ident, $item:ty, $parent:ty, $list_q:expr, $count_q:expr, $extract:ident) => {
        pub struct $desc;
        impl MlListDescriptor for $desc {
            type Item = $item;
            type Parent = $parent;
            const LIST_QUERY: VlcMlListQuery = $list_q;
            const COUNT_QUERY: VlcMlListQuery = $count_q;

            fn extract_list(list: VlcMlEntityList) -> Option<Vec<Self::Item>> {
                $extract(list)
            }
        }
        $vis type $alias = List<$desc>;
    };
}

define_list_descriptor!(
    pub AllAudioDescriptor,
    AllAudio,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListAudios,
    VlcMlListQuery::CountAudios,
    extract_media_list
);
define_list_descriptor!(
    pub AllVideosDescriptor,
    AllVideos,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListVideos,
    VlcMlListQuery::CountVideos,
    extract_media_list
);
define_list_descriptor!(
    pub AllAlbumsDescriptor,
    AllAlbums,
    VlcMlAlbum,
    VlcMlMedia,
    VlcMlListQuery::ListAlbums,
    VlcMlListQuery::CountAlbums,
    extract_album_list
);
define_list_descriptor!(
    pub AllEntryPointsDescriptor,
    AllEntryPoints,
    VlcMlFolder,
    VlcMlFolder,
    VlcMlListQuery::ListEntryPoints,
    VlcMlListQuery::CountEntryPoints,
    extract_folder_list
);

define_list_descriptor!(
    pub AllArtistsListDescriptor,
    AllArtistsList,
    VlcMlArtist,
    VlcMlMedia,
    VlcMlListQuery::ListArtists,
    VlcMlListQuery::CountArtists,
    extract_artist_list
);
define_list_descriptor!(
    pub ArtistAlbumListDescriptor,
    ArtistAlbumList,
    VlcMlAlbum,
    VlcMlAlbum,
    VlcMlListQuery::ListArtistAlbums,
    VlcMlListQuery::CountArtistAlbums,
    extract_album_list
);
define_list_descriptor!(
    pub ArtistTracksListDescriptor,
    ArtistTracksList,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListArtistTracks,
    VlcMlListQuery::CountArtistTracks,
    extract_media_list
);
define_list_descriptor!(
    pub AlbumTracksListDescriptor,
    AlbumTracksList,
    VlcMlMedia,
    VlcMlAlbum,
    VlcMlListQuery::ListAlbumTracks,
    VlcMlListQuery::CountAlbumTracks,
    extract_media_list
);

define_list_descriptor!(
    pub AllGenresListDescriptor,
    AllGenresList,
    VlcMlGenre,
    VlcMlMedia,
    VlcMlListQuery::ListGenres,
    VlcMlListQuery::CountGenres,
    extract_genre_list
);
define_list_descriptor!(
    pub GenreAlbumListDescriptor,
    GenreAlbumList,
    VlcMlAlbum,
    VlcMlAlbum,
    VlcMlListQuery::ListGenreAlbums,
    VlcMlListQuery::CountGenreAlbums,
    extract_album_list
);
define_list_descriptor!(
    pub GenreTracksListDescriptor,
    GenreTracksList,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListGenreTracks,
    VlcMlListQuery::CountGenreTracks,
    extract_media_list
);

define_list_descriptor!(
    pub PlaylistsListDescriptor,
    PlaylistsList,
    VlcMlPlaylist,
    VlcMlPlaylist,
    VlcMlListQuery::ListPlaylists,
    VlcMlListQuery::CountPlaylists,
    extract_playlist_list
);
define_list_descriptor!(
    pub PlaylistMediaListDescriptor,
    PlaylistMediaList,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListPlaylistMedia,
    VlcMlListQuery::CountPlaylistMedia,
    extract_media_list
);

define_list_descriptor!(
    pub MediaFolderListDescriptor,
    MediaFolderList,
    VlcMlMedia,
    VlcMlMedia,
    VlcMlListQuery::ListFolderMedia,
    VlcMlListQuery::CountFolderMedia,
    extract_media_list
);
define_list_descriptor!(
    pub SubfoldersListDescriptor,
    SubfoldersList,
    VlcMlFolder,
    VlcMlFolder,
    VlcMlListQuery::ListSubfolders,
    VlcMlListQuery::CountSubfolders,
    extract_folder_list
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct RecordedCall {
        query: Option<VlcMlListQuery>,
        public_only: bool,
        arg: Option<VlcMlListArg>,
    }

    struct MockBackend {
        media: Vec<VlcMlMedia>,
        albums: Vec<VlcMlAlbum>,
        album_tracks: Vec<(i64, VlcMlMedia)>,
        artists: Vec<VlcMlArtist>,
        playlists: Vec<VlcMlPlaylist>,
        folders: Vec<VlcMlFolder>,
        fail_lists: bool,
        last_call: Mutex<RecordedCall>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                media: vec![
                    VlcMlMedia {
                        id: 1,
                        title: Some("Public Track".into()),
                        is_public: true,
                        media_type: VlcMlMediaType::Audio,
                        ..Default::default()
                    },
                    VlcMlMedia {
                        id: 2,
                        title: Some("Private Track".into()),
                        is_public: false,
                        media_type: VlcMlMediaType::Audio,
                        ..Default::default()
                    },
                ],
                albums: vec![
                    VlcMlAlbum {
                        id: 10,
                        title: Some("Public Album".into()),
                        ..Default::default()
                    },
                    VlcMlAlbum {
                        id: 11,
                        title: Some("Private Album".into()),
                        ..Default::default()
                    },
                ],
                album_tracks: vec![
                    (
                        10,
                        VlcMlMedia {
                            id: 100,
                            is_public: true,
                            ..Default::default()
                        },
                    ),
                    (
                        11,
                        VlcMlMedia {
                            id: 101,
                            is_public: false,
                            ..Default::default()
                        },
                    ),
                ],
                artists: vec![VlcMlArtist {
                    id: 20,
                    name: Some("Artist".into()),
                    ..Default::default()
                }],
                playlists: vec![VlcMlPlaylist {
                    id: 30,
                    name: Some("Playlist".into()),
                    ..Default::default()
                }],
                folders: vec![VlcMlFolder {
                    id: 40,
                    name: Some("Folder".into()),
                    present: true,
                    ..Default::default()
                }],
                fail_lists: false,
                last_call: Mutex::new(RecordedCall::default()),
            }
        }

        fn record(&self, query: VlcMlListQuery, params: &VlcMlQueryParams, arg: VlcMlListArg) {
            if let Ok(mut guard) = self.last_call.lock() {
                *guard = RecordedCall {
                    query: Some(query),
                    public_only: params.public_only,
                    arg: Some(arg),
                };
            }
        }

        fn filter_media<'a>(&'a self, items: impl Iterator<Item = &'a VlcMlMedia>, params: &VlcMlQueryParams) -> Vec<VlcMlMedia> {
            items
                .filter(|m| !params.public_only || m.is_public)
                .cloned()
                .collect()
        }
    }

    impl MediaLibraryBackend for MockBackend {
        fn get(&self, query: VlcMlGetQuery, id: i64) -> Option<VlcMlEntity> {
            match query {
                VlcMlGetQuery::Media => self
                    .media
                    .iter()
                    .find(|m| m.id == id)
                    .cloned()
                    .map(VlcMlEntity::Media),
                VlcMlGetQuery::Album => self
                    .albums
                    .iter()
                    .find(|a| a.id == id)
                    .cloned()
                    .map(VlcMlEntity::Album),
                VlcMlGetQuery::Artist => self
                    .artists
                    .iter()
                    .find(|a| a.id == id)
                    .cloned()
                    .map(VlcMlEntity::Artist),
                VlcMlGetQuery::Playlist => self
                    .playlists
                    .iter()
                    .find(|p| p.id == id)
                    .cloned()
                    .map(VlcMlEntity::Playlist),
                VlcMlGetQuery::Folder => self
                    .folders
                    .iter()
                    .find(|f| f.id == id)
                    .cloned()
                    .map(VlcMlEntity::Folder),
                _ => None,
            }
        }

        fn count(
            &self,
            query: VlcMlListQuery,
            params: &VlcMlQueryParams,
            arg: VlcMlListArg,
        ) -> VlcResult<usize> {
            self.record(query, params, arg);
            if self.fail_lists {
                return Err(VlcError::Generic("backend failure".into()));
            }
            match (query, arg) {
                (VlcMlListQuery::CountAudios, VlcMlListArg::None) => {
                    Ok(self.filter_media(self.media.iter(), params).len())
                }
                (VlcMlListQuery::CountAlbumTracks, VlcMlListArg::Id(album_id)) => Ok(self
                    .filter_media(
                        self.album_tracks
                            .iter()
                            .filter(move |(aid, _)| *aid == album_id)
                            .map(|(_, m)| m),
                        params,
                    )
                    .len()),
                (VlcMlListQuery::CountArtists, VlcMlListArg::IncludeAll(false)) => {
                    Ok(self.artists.len())
                }
                (VlcMlListQuery::CountPlaylists, VlcMlListArg::PlaylistType(VlcMlPlaylistType::All)) => {
                    Ok(self.playlists.len())
                }
                (VlcMlListQuery::CountEntryPoints, VlcMlListArg::ListBanned(false)) => {
                    Ok(self.folders.len())
                }
                _ => Ok(0),
            }
        }

        fn list(
            &self,
            query: VlcMlListQuery,
            params: &VlcMlQueryParams,
            arg: VlcMlListArg,
        ) -> VlcResult<VlcMlEntityList> {
            self.record(query, params, arg);
            if self.fail_lists {
                return Err(VlcError::Generic("backend failure".into()));
            }
            match (query, arg) {
                (VlcMlListQuery::ListAudios, VlcMlListArg::None) => {
                    Ok(VlcMlEntityList::Media(self.filter_media(self.media.iter(), params)))
                }
                (VlcMlListQuery::ListArtists, VlcMlListArg::IncludeAll(false)) => {
                    Ok(VlcMlEntityList::Artists(self.artists.clone()))
                }
                (VlcMlListQuery::ListPlaylists, VlcMlListArg::PlaylistType(VlcMlPlaylistType::All)) => {
                    Ok(VlcMlEntityList::Playlists(self.playlists.clone()))
                }
                (VlcMlListQuery::ListEntryPoints, VlcMlListArg::ListBanned(false)) => {
                    Ok(VlcMlEntityList::Folders(self.folders.clone()))
                }
                (VlcMlListQuery::ListAlbumTracks, VlcMlListArg::Id(album_id)) => {
                    let tracks = self.filter_media(
                        self.album_tracks
                            .iter()
                            .filter(move |(aid, _)| *aid == album_id)
                            .map(|(_, m)| m),
                        params,
                    );
                    Ok(VlcMlEntityList::Media(tracks))
                }
                _ => Err(VlcError::Unsupported("unhandled query".into())),
            }
        }
    }

    #[test]
    fn object_get_enforces_unknown_and_private_rules() {
        let backend = Arc::new(MockBackend::new());
        let public_only_ctx = MediaLibraryContext::new(backend.clone(), false);
        let shared_ctx = MediaLibraryContext::new(backend, true);

        assert_eq!(Media::get(&public_only_ctx, 999), Err(MlError::UnknownObject));
        assert_eq!(Media::get(&public_only_ctx, 2), Err(MlError::ForbiddenAccess));
        assert_eq!(Media::get(&public_only_ctx, 1).unwrap().id, 1);
        assert_eq!(Media::get(&shared_ctx, 2).unwrap().id, 2);

        // Album privacy depends on whether it has >= 1 public track.
        assert_eq!(Album::get(&public_only_ctx, 11), Err(MlError::ForbiddenAccess));
        assert_eq!(Album::get(&public_only_ctx, 10).unwrap().id, 10);
        assert_eq!(AlbumTracksList::get(&shared_ctx, 11).unwrap().id, 11);
    }

    #[test]
    fn list_and_count_special_args_and_public_override() {
        let backend = Arc::new(MockBackend::new());
        let ctx = MediaLibraryContext::new(backend.clone(), false);

        // Even if caller passes public_only = false, List::list enforces !share_private_media.
        let qp = VlcMlQueryParams::create();
        let audios = AllAudio::list(&ctx, &qp, None).unwrap();
        assert_eq!(audios.len(), 1);
        assert_eq!(audios[0].id, 1);
        assert_eq!(AllAudio::count(&ctx, None), 1);

        assert_eq!(AllArtistsList::count(&ctx, None), 1);
        let last = backend.last_call.lock().unwrap();
        assert_eq!(last.query, Some(VlcMlListQuery::CountArtists));
        assert_eq!(last.arg, Some(VlcMlListArg::IncludeAll(false)));
        assert!(last.public_only);
        drop(last);

        assert_eq!(PlaylistsList::list(&ctx, &qp, None).unwrap().len(), 1);
        assert_eq!(
            backend.last_call.lock().unwrap().arg,
            Some(VlcMlListArg::PlaylistType(VlcMlPlaylistType::All))
        );

        assert_eq!(AllEntryPoints::count(&ctx, None), 1);
        assert_eq!(
            backend.last_call.lock().unwrap().arg,
            Some(VlcMlListArg::ListBanned(false))
        );
    }

    #[test]
    fn list_and_count_degrade_gracefully_on_backend_error() {
        let mut backend = MockBackend::new();
        backend.fail_lists = true;
        let ctx = MediaLibraryContext::new(Arc::new(backend), true);
        let qp = VlcMlQueryParams::create();

        assert_eq!(AllAudio::count(&ctx, None), 0);
        assert_eq!(AllAudio::list(&ctx, &qp, None), None);
        assert_eq!(MlError::ForbiddenAccess.what(), "Private element");
        assert_eq!(MlError::UnknownObject.what(), "Unknown element");
        assert!(PUBLIC_ONLY_QP.public_only);
    }
}
