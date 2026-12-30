//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/entities.cpp`.
//!
//! Medialibrary C++ -> C/Rust entity conversion and `input_item_t` construction.
//!
//! # Provenance & License
//! - Upstream file: `videolan/vlc/modules/misc/medialibrary/entities.cpp`
//! - Copyright © 2008-2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use crate::prelude::*;
use std::sync::Arc;

/// Special artist ID reserved by libmedialibrary for unknown artists.
pub const UNKNOWN_ARTIST_ID: i64 = 1;
/// Special artist ID reserved by libmedialibrary for various artists.
pub const VARIOUS_ARTIST_ID: i64 = 2;

/// Number of thumbnail size slots (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Localized fallback string used for unknown artist entries.
pub const UNKNOWN_ARTIST_STR: &str = "Unknown Artist";
/// Localized fallback string used for various-artist entries (matches upstream spelling).
pub const VARIOUS_ARTIST_STR: &str = "Various Artist";
/// Localized fallback string used for untitled albums.
pub const UNKNOWN_ALBUM_STR: &str = "Unknown album";

/// Error raised when accessing an MRL on a removed filesystem device
/// (`medialibrary::fs::errors::DeviceRemoved`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct DeviceRemovedError;

impl std::fmt::Display for DeviceRemovedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("medialibrary device removed")
    }
}

impl std::error::Error for DeviceRemovedError {}

// ---------------------------------------------------------------------------
// Upstream `medialibrary::*` domain enums & trait interfaces (read-only view)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum ThumbnailSizeType {
    Thumbnail = 0,
    Banner = 1,
    Count = 2,
}

impl ThumbnailSizeType {
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(Self::Thumbnail),
            1 => Some(Self::Banner),
            _ => None,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThumbnailStatus {
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaType {
    Unknown,
    Video,
    Audio,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSubType {
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
    SubscriptionEpisode,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FileType {
    Unknown,
    Main,
    Part,
    Soundtrack,
    Subtitles,
    Playlist,
}

pub trait IVideoTrack {
    fn codec(&self) -> &str;
    fn language(&self) -> &str;
    fn description(&self) -> &str;
    fn bitrate(&self) -> u32;
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn fps_num(&self) -> u32;
    fn fps_den(&self) -> u32;
    fn sar_num(&self) -> u32;
    fn sar_den(&self) -> u32;
}

pub trait IAudioTrack {
    fn codec(&self) -> &str;
    fn language(&self) -> &str;
    fn description(&self) -> &str;
    fn bitrate(&self) -> u32;
    fn nb_channels(&self) -> u32;
    fn sample_rate(&self) -> u32;
}

pub trait ISubtitleTrack {
    fn codec(&self) -> &str;
    fn language(&self) -> &str;
    fn description(&self) -> &str;
    fn encoding(&self) -> &str;
}

pub trait IShowEpisode {
    fn episode_id(&self) -> u32;
    fn season_id(&self) -> u32;
    fn short_summary(&self) -> &str;
    fn tvdb_id(&self) -> &str;
    fn show(&self) -> Option<Arc<dyn IShow>>;
}

pub trait IMovie {
    fn imdb_id(&self) -> &str;
    fn short_summary(&self) -> &str;
}

pub trait IFile {
    fn file_type(&self) -> FileType;
    fn size(&self) -> i64;
    fn last_modification_date(&self) -> i64;
    fn is_removable(&self) -> bool;
    fn is_external(&self) -> bool;
    fn mrl(&self) -> Result<String, DeviceRemovedError>;
}

pub trait IArtist {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
    fn short_bio(&self) -> &str;
    fn music_brainz_id(&self) -> &str;
    fn nb_albums(&self) -> u32;
    fn nb_tracks(&self) -> u32;
    fn nb_present_tracks(&self) -> u32;
    fn is_favorite(&self) -> bool;
    fn thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus;
    fn thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str;
}

pub trait IAlbum {
    fn id(&self) -> i64;
    fn title(&self) -> &str;
    fn short_summary(&self) -> &str;
    fn nb_tracks(&self) -> u32;
    fn nb_present_tracks(&self) -> u32;
    fn nb_discs(&self) -> u32;
    fn duration(&self) -> i64;
    fn release_year(&self) -> u32;
    fn is_favorite(&self) -> bool;
    fn album_artist(&self) -> Option<Arc<dyn IArtist>>;
    fn thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus;
    fn thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str;
}

pub trait IGenre {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
    fn nb_tracks(&self) -> usize;
    fn is_favorite(&self) -> bool;
    fn has_thumbnail(&self, size: ThumbnailSizeType) -> bool;
    fn thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str;
}

pub trait IShow {
    fn id(&self) -> i64;
    fn title(&self) -> &str;
    fn artwork_mrl(&self) -> &str;
    fn tvdb_id(&self) -> &str;
    fn short_summary(&self) -> &str;
    fn release_date(&self) -> u32;
    fn nb_episodes(&self) -> u32;
    fn nb_seasons(&self) -> u32;
}

pub trait ILabel {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
}

pub trait IMediaGroup {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
    fn nb_total_media(&self) -> u32;
    fn nb_video(&self) -> u32;
    fn nb_audio(&self) -> u32;
    fn nb_unknown(&self) -> u32;
    fn nb_present_media(&self) -> u32;
    fn nb_present_video(&self) -> u32;
    fn nb_present_audio(&self) -> u32;
    fn nb_present_unknown(&self) -> u32;
    fn nb_seen(&self) -> u32;
    fn nb_present_seen(&self) -> u32;
    fn duration(&self) -> i64;
    fn creation_date(&self) -> i64;
    fn last_modification_date(&self) -> i64;
}

pub trait IPlaylist {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
    fn artwork_mrl(&self) -> &str;
    fn mrl(&self) -> &str;
    fn nb_media(&self) -> u32;
    fn nb_video(&self) -> u32;
    fn nb_audio(&self) -> u32;
    fn nb_unknown(&self) -> u32;
    fn nb_present_media(&self) -> u32;
    fn nb_present_video(&self) -> u32;
    fn nb_present_audio(&self) -> u32;
    fn nb_present_unknown(&self) -> u32;
    fn creation_date(&self) -> u32;
    fn duration(&self) -> i64;
    fn nb_duration_unknown(&self) -> u32;
    fn is_read_only(&self) -> bool;
    fn is_favorite(&self) -> bool;
}

pub trait IFolder {
    fn id(&self) -> i64;
    fn name(&self) -> &str;
    fn mrl(&self) -> Result<String, DeviceRemovedError>;
    fn nb_media(&self) -> u32;
    fn nb_audio(&self) -> u32;
    fn nb_video(&self) -> u32;
    fn duration(&self) -> i64;
    fn is_banned(&self) -> bool;
    fn is_favorite(&self) -> bool;
}

pub trait IBookmark {
    fn media_id(&self) -> i64;
    fn time(&self) -> i64;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
}

pub trait IMedia {
    fn id(&self) -> i64;
    fn media_type(&self) -> MediaType;
    fn sub_type(&self) -> MediaSubType;
    fn release_date(&self) -> i32;
    fn duration(&self) -> i64;
    fn is_favorite(&self) -> bool;
    fn play_count(&self) -> u32;
    fn last_position(&self) -> f64;
    fn last_played_date(&self) -> i64;
    fn is_public(&self) -> bool;
    fn title(&self) -> &str;
    fn file_name(&self) -> &str;

    fn artist_id(&self) -> i64;
    fn album_id(&self) -> i64;
    fn disc_number(&self) -> i32;
    fn genre_id(&self) -> i64;
    fn track_number(&self) -> i32;

    fn movie(&self) -> Option<Arc<dyn IMovie>>;
    fn show_episode(&self) -> Option<Arc<dyn IShowEpisode>>;
    fn album(&self) -> Option<Arc<dyn IAlbum>>;
    fn artist(&self) -> Option<Arc<dyn IArtist>>;

    fn files(&self) -> Vec<Arc<dyn IFile>>;
    fn video_tracks(&self) -> Vec<Arc<dyn IVideoTrack>>;
    fn audio_tracks(&self) -> Vec<Arc<dyn IAudioTrack>>;
    fn subtitle_tracks(&self) -> Vec<Arc<dyn ISubtitleTrack>>;

    fn thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus;
    fn thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str;
}

// ---------------------------------------------------------------------------
// VLC Media Library Output Types (`vlc_ml_*_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlFileType {
    #[default]
    Unknown = 0,
    Main = 1,
    Part = 2,
    Soundtrack = 3,
    Subtitle = 4,
    Playlist = 5,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

const _: () = {
    assert!(VlcMlThumbnailSize::Small as u32 == ThumbnailSizeType::Thumbnail as u32);
    assert!(VlcMlThumbnailSize::Banner as u32 == ThumbnailSizeType::Banner as u32);
    assert!(VLC_ML_THUMBNAIL_SIZE_COUNT == ThumbnailSizeType::Count as usize);
};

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

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlShow {
    pub id: i64,
    pub name: Option<String>,
    pub summary: Option<String>,
    pub artwork_mrl: Option<String>,
    pub tvdb_id: Option<String>,
    pub release_year: u32,
    pub nb_episodes: u32,
    pub nb_seasons: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlLabel {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: Option<String>,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlTrackSpecific {
    None,
    Audio {
        nb_channels: u32,
        sample_rate: u32,
    },
    Video {
        height: u32,
        width: u32,
        sar_num: u32,
        sar_den: u32,
        fps_num: u32,
        fps_den: u32,
    },
    Subtitle {
        encoding: Option<String>,
    },
}

impl Default for VlcMlTrackSpecific {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: Option<String>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub specific: VlcMlTrackSpecific,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcMlMediaSpecific {
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack {
        artist_id: i64,
        album_id: i64,
        genre_id: i64,
        track_nb: i32,
        disc_nb: i32,
    },
}

impl Default for VlcMlMediaSpecific {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    /// Duration in milliseconds.
    pub duration: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: Option<String>,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub specific: VlcMlMediaSpecific,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGroup {
    pub id: i64,
    pub name: Option<String>,
    pub nb_total_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    pub nb_unknown: u32,
    pub nb_present_media: u32,
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub nb_seen: u32,
    pub nb_present_seen: u32,
    pub duration: i64,
    pub creation_date: i64,
    pub last_modification_date: i64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
    pub nb_present_video: u32,
    pub nb_present_audio: u32,
    pub nb_present_unknown: u32,
    pub creation_date: u32,
    /// Duration in milliseconds.
    pub duration: i64,
    pub nb_duration_unknown: u32,
    pub is_read_only: bool,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlArtist {
    pub id: i64,
    pub name: Option<String>,
    pub shortbio: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub mb_id: Option<String>,
    pub nb_album: u32,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub artist: Option<String>,
    pub artist_id: i64,
    pub nb_tracks: u32,
    pub nb_present_tracks: u32,
    pub nb_discs: u32,
    /// Duration in milliseconds.
    pub duration: i64,
    pub year: u32,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlGenre {
    pub id: i64,
    pub name: Option<String>,
    pub nb_tracks: usize,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFolder {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: Option<String>,
    pub nb_media: u32,
    pub nb_video: u32,
    pub nb_audio: u32,
    /// Sum of all member durations in milliseconds.
    pub duration: i64,
    pub is_favorite: bool,
    pub present: bool,
    pub banned: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlBookmark {
    pub media_id: i64,
    pub time: i64,
    pub name: Option<String>,
    pub description: Option<String>,
}

// ---------------------------------------------------------------------------
// Input Item representation for `MediaToInputItem`
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    File,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemNet {
    Unknown,
}

/// Pure-Rust representation of `input_item_t` populated by `media_to_input_item`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net: InputItemNet,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net: InputItemNet,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            net,
            meta: VlcMeta::new(),
        }
    }

    pub fn set_artwork_url(&mut self, url: &str) {
        self.meta.set("artwork_url", url);
    }

    pub fn set_show_name(&mut self, show_name: &str) {
        self.meta.set("show_name", show_name);
    }

    pub fn set_title(&mut self, title: &str) {
        self.meta.set("title", title);
    }

    pub fn set_disc_number(&mut self, disc_number: &str) {
        self.meta.set("disc_number", disc_number);
    }

    pub fn set_track_number(&mut self, track_number: &str) {
        self.meta.set("track_number", track_number);
    }

    pub fn set_track_total(&mut self, track_total: &str) {
        self.meta.set("track_total", track_total);
    }

    pub fn set_album(&mut self, album: &str) {
        self.meta.set("album", album);
    }

    pub fn set_artist(&mut self, artist: &str) {
        self.meta.set("artist", artist);
    }
}

// ---------------------------------------------------------------------------
// Conversion Helpers (`strdup_helper`, `convertThumbnails`, `Convert`, etc.)
// ---------------------------------------------------------------------------

/// Mirrors C++ `strdup_helper`: returns `None` when `src` is empty, `Some(src.to_string())` otherwise.
#[inline]
pub fn strdup_helper(src: &str) -> Option<String> {
    if src.is_empty() {
        None
    } else {
        Some(src.to_string())
    }
}

/// Maps `medialibrary::ThumbnailStatus` to `VlcMlThumbnailStatus`.
pub const fn map_thumbnail_status(status: ThumbnailStatus) -> VlcMlThumbnailStatus {
    match status {
        ThumbnailStatus::Available => VlcMlThumbnailStatus::Available,
        ThumbnailStatus::Missing => VlcMlThumbnailStatus::Missing,
        ThumbnailStatus::Failure => VlcMlThumbnailStatus::Failure,
        ThumbnailStatus::PersistentFailure => VlcMlThumbnailStatus::PersistentFailure,
        ThumbnailStatus::Crash => VlcMlThumbnailStatus::Crash,
    }
}

/// Trait unifying entities that expose thumbnail status and MRL per size slot.
pub trait HasThumbnails {
    fn get_thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus;
    fn get_thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str;
}

impl<T: IMedia + ?Sized> HasThumbnails for T {
    fn get_thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus {
        self.thumbnail_status(size)
    }
    fn get_thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str {
        self.thumbnail_mrl(size)
    }
}

struct MediaThumbAdapter<'a>(&'a dyn IMedia);
impl HasThumbnails for MediaThumbAdapter<'_> {
    fn get_thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus {
        self.0.thumbnail_status(size)
    }
    fn get_thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str {
        self.0.thumbnail_mrl(size)
    }
}

struct AlbumThumbAdapter<'a>(&'a dyn IAlbum);
impl HasThumbnails for AlbumThumbAdapter<'_> {
    fn get_thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus {
        self.0.thumbnail_status(size)
    }
    fn get_thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str {
        self.0.thumbnail_mrl(size)
    }
}

struct ArtistThumbAdapter<'a>(&'a dyn IArtist);
impl HasThumbnails for ArtistThumbAdapter<'_> {
    fn get_thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus {
        self.0.thumbnail_status(size)
    }
    fn get_thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str {
        self.0.thumbnail_mrl(size)
    }
}

/// Mirrors `convertThumbnails<T>(input, output)`.
pub fn convert_thumbnails(
    input: &dyn HasThumbnails,
    output: &mut [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
) -> VlcResult<()> {
    for (i, slot) in output.iter_mut().enumerate() {
        let size_type = ThumbnailSizeType::from_index(i)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid thumbnail index {i}")))?;
        slot.status = map_thumbnail_status(input.get_thumbnail_status(size_type));
        if slot.status != VlcMlThumbnailStatus::Available {
            slot.mrl = None;
            continue;
        }
        let thumbnail_mrl = input.get_thumbnail_mrl(size_type);
        if thumbnail_mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "available thumbnail must have a non-empty MRL".to_string(),
            ));
        }
        slot.mrl = strdup_helper(thumbnail_mrl);
    }
    Ok(())
}

/// Mirrors `artistName(const medialibrary::IArtist*)`.
pub fn artist_name(artist: &dyn IArtist) -> &str {
    match artist.id() {
        UNKNOWN_ARTIST_ID => UNKNOWN_ARTIST_STR,
        VARIOUS_ARTIST_ID => VARIOUS_ARTIST_STR,
        _ => artist.name(),
    }
}

pub fn convert_show_episode(
    input: &dyn IShowEpisode,
    output: &mut VlcMlShowEpisode,
) -> VlcResult<()> {
    output.episode_nb = input.episode_id();
    output.season_number = input.season_id();
    output.summary = strdup_helper(input.short_summary());
    output.tvdb_id = strdup_helper(input.tvdb_id());
    Ok(())
}

pub fn convert_movie(input: &dyn IMovie, output: &mut VlcMlMovie) -> VlcResult<()> {
    output.imdb_id = strdup_helper(input.imdb_id());
    output.summary = strdup_helper(input.short_summary());
    Ok(())
}

fn convert_tracks_common(
    output: &mut VlcMlMediaTrack,
    codec: &str,
    language: &str,
    desc: &str,
) {
    output.codec = strdup_helper(codec);
    output.language = strdup_helper(language);
    output.description = strdup_helper(desc);
}

fn convert_tracks(input_media: &dyn IMedia, output_media: &mut VlcMlMedia) -> VlcResult<()> {
    let video_tracks = input_media.video_tracks();
    let audio_tracks = input_media.audio_tracks();
    let subtitle_tracks = input_media.subtitle_tracks();

    let nb_items = video_tracks.len() + audio_tracks.len() + subtitle_tracks.len();
    output_media.tracks = Vec::with_capacity(nb_items);

    for t in &video_tracks {
        let mut output = VlcMlMediaTrack::default();
        convert_tracks_common(&mut output, t.codec(), t.language(), t.description());
        output.track_type = VlcMlTrackType::Video;
        output.bitrate = t.bitrate();
        output.specific = VlcMlTrackSpecific::Video {
            width: t.width(),
            height: t.height(),
            fps_num: t.fps_num(),
            fps_den: t.fps_den(),
            sar_num: t.sar_num(),
            sar_den: t.sar_den(),
        };
        output_media.tracks.push(output);
    }

    for t in &audio_tracks {
        let mut output = VlcMlMediaTrack::default();
        convert_tracks_common(&mut output, t.codec(), t.language(), t.description());
        output.track_type = VlcMlTrackType::Audio;
        output.bitrate = t.bitrate();
        output.specific = VlcMlTrackSpecific::Audio {
            nb_channels: t.nb_channels(),
            sample_rate: t.sample_rate(),
        };
        output_media.tracks.push(output);
    }

    for t in &subtitle_tracks {
        let mut output = VlcMlMediaTrack::default();
        convert_tracks_common(&mut output, t.codec(), t.language(), t.description());
        output.track_type = VlcMlTrackType::Subtitle;
        output.specific = VlcMlTrackSpecific::Subtitle {
            encoding: strdup_helper(t.encoding()),
        };
        output_media.tracks.push(output);
    }

    Ok(())
}

pub fn convert_media(input: &dyn IMedia, output: &mut VlcMlMedia) -> VlcResult<()> {
    output.id = input.id();

    match input.media_type() {
        MediaType::Audio => {
            output.media_type = VlcMlMediaType::Audio;
            match input.sub_type() {
                MediaSubType::AlbumTrack => {
                    output.subtype = VlcMlMediaSubtype::AlbumTrack;
                    output.specific = VlcMlMediaSpecific::AlbumTrack {
                        artist_id: input.artist_id(),
                        album_id: input.album_id(),
                        disc_nb: input.disc_number(),
                        genre_id: input.genre_id(),
                        track_nb: input.track_number(),
                    };
                }
                MediaSubType::Unknown | MediaSubType::SubscriptionEpisode => {
                    output.subtype = VlcMlMediaSubtype::Unknown;
                    output.specific = VlcMlMediaSpecific::None;
                }
                MediaSubType::Movie | MediaSubType::ShowEpisode => {
                    return Err(VlcError::InvalidArg(
                        "invalid audio media subtype".to_string(),
                    ));
                }
            }
        }
        MediaType::Video => {
            output.media_type = VlcMlMediaType::Video;
            match input.sub_type() {
                MediaSubType::Movie => {
                    output.subtype = VlcMlMediaSubtype::Movie;
                    let movie = input
                        .movie()
                        .ok_or_else(|| VlcError::NotFound("missing movie entity".to_string()))?;
                    let mut ml_movie = VlcMlMovie::default();
                    convert_movie(movie.as_ref(), &mut ml_movie)?;
                    output.specific = VlcMlMediaSpecific::Movie(ml_movie);
                }
                MediaSubType::ShowEpisode => {
                    output.subtype = VlcMlMediaSubtype::ShowEpisode;
                    let episode = input.show_episode().ok_or_else(|| {
                        VlcError::NotFound("missing show episode entity".to_string())
                    })?;
                    let mut ml_episode = VlcMlShowEpisode::default();
                    convert_show_episode(episode.as_ref(), &mut ml_episode)?;
                    output.specific = VlcMlMediaSpecific::ShowEpisode(ml_episode);
                }
                MediaSubType::Unknown | MediaSubType::SubscriptionEpisode => {
                    output.subtype = VlcMlMediaSubtype::Unknown;
                    output.specific = VlcMlMediaSpecific::None;
                }
                MediaSubType::AlbumTrack => {
                    return Err(VlcError::InvalidArg(
                        "invalid video media subtype AlbumTrack".to_string(),
                    ));
                }
            }
        }
        MediaType::Unknown => {
            output.media_type = VlcMlMediaType::Unknown;
            output.subtype = VlcMlMediaSubtype::Unknown;
            output.specific = VlcMlMediaSpecific::None;
        }
    }

    output.year = input.release_date();
    output.duration = input.duration();
    output.is_favorite = input.is_favorite();
    output.playcount = input.play_count();
    output.progress = input.last_position();
    output.last_played_date = input.last_played_date();
    output.is_public = input.is_public();

    // Upstream uses `strdup(input->title().c_str())` unconditionally (keeps empty string).
    output.title = Some(input.title().to_string());

    let files = input.files();
    output.files = ml_convert_list(&files, |f| {
        let mut out = VlcMlFile::default();
        convert_file(f.as_ref(), &mut out)?;
        Ok(out)
    })?;
    output.filename = strdup_helper(input.file_name());

    convert_tracks(input, output)?;
    convert_thumbnails(&MediaThumbAdapter(input), &mut output.thumbnails)?;

    Ok(())
}

pub fn convert_file(input: &dyn IFile, output: &mut VlcMlFile) -> VlcResult<()> {
    output.file_type = match input.file_type() {
        FileType::Main => VlcMlFileType::Main,
        FileType::Part => VlcMlFileType::Part,
        FileType::Soundtrack => VlcMlFileType::Soundtrack,
        FileType::Subtitles => VlcMlFileType::Subtitle,
        FileType::Playlist => VlcMlFileType::Playlist,
        FileType::Unknown => {
            return Err(VlcError::InvalidArg(
                "unexpected FileType::Unknown".to_string(),
            ));
        }
    };

    output.size = input.size();
    output.last_modification_date = input.last_modification_date();
    output.removable = input.is_removable();
    output.present = true;

    match input.mrl() {
        Ok(mrl) => {
            output.mrl = strdup_helper(&mrl);
        }
        Err(DeviceRemovedError) => {
            output.mrl = None;
            output.present = false;
        }
    }

    output.external = input.is_external();
    Ok(())
}

pub fn convert_album(input: &dyn IAlbum, output: &mut VlcMlAlbum) -> VlcResult<()> {
    output.id = input.id();
    output.nb_tracks = input.nb_tracks();
    output.nb_present_tracks = input.nb_present_tracks();
    output.nb_discs = input.nb_discs();
    output.duration = input.duration();
    output.year = input.release_year();
    output.is_favorite = input.is_favorite();

    output.title = strdup_helper(input.title());
    output.summary = strdup_helper(input.short_summary());

    convert_thumbnails(&AlbumThumbAdapter(input), &mut output.thumbnails)?;

    if let Some(artist) = input.album_artist() {
        output.artist_id = artist.id();
        output.artist = Some(artist_name(artist.as_ref()).to_string());
    }
    Ok(())
}

pub fn convert_artist(input: &dyn IArtist, output: &mut VlcMlArtist) -> VlcResult<()> {
    output.id = input.id();
    output.nb_album = input.nb_albums();
    output.nb_tracks = input.nb_tracks();
    output.nb_present_tracks = input.nb_present_tracks();
    output.name = Some(artist_name(input).to_string());
    output.is_favorite = input.is_favorite();
    output.shortbio = strdup_helper(input.short_bio());
    output.mb_id = strdup_helper(input.music_brainz_id());

    convert_thumbnails(&ArtistThumbAdapter(input), &mut output.thumbnails)
}

pub fn convert_genre(input: &dyn IGenre, output: &mut VlcMlGenre) -> VlcResult<()> {
    output.id = input.id();
    output.nb_tracks = input.nb_tracks();
    output.is_favorite = input.is_favorite();

    if input.name().is_empty() {
        return Err(VlcError::InvalidArg(
            "genre name must not be empty".to_string(),
        ));
    }
    output.name = strdup_helper(input.name());

    for i in (VlcMlThumbnailSize::Small as usize)..VLC_ML_THUMBNAIL_SIZE_COUNT {
        let size_type = ThumbnailSizeType::from_index(i)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid thumbnail index {i}")))?;
        if input.has_thumbnail(size_type) {
            let thumbnail_mrl = input.thumbnail_mrl(size_type);
            if thumbnail_mrl.is_empty() {
                return Err(VlcError::InvalidArg(
                    "genre thumbnail MRL must not be empty".to_string(),
                ));
            }
            output.thumbnails[i].mrl = strdup_helper(thumbnail_mrl);
        }
    }

    Ok(())
}

pub fn convert_show(input: &dyn IShow, output: &mut VlcMlShow) -> VlcResult<()> {
    output.id = input.id();
    output.release_year = input.release_date();
    output.nb_episodes = input.nb_episodes();
    output.nb_seasons = input.nb_seasons();

    output.name = strdup_helper(input.title());
    output.artwork_mrl = strdup_helper(input.artwork_mrl());
    output.tvdb_id = strdup_helper(input.tvdb_id());
    output.summary = strdup_helper(input.short_summary());
    Ok(())
}

pub fn convert_label(input: &dyn ILabel, output: &mut VlcMlLabel) -> VlcResult<()> {
    if input.name().is_empty() {
        return Err(VlcError::InvalidArg(
            "label name must not be empty".to_string(),
        ));
    }
    output.name = strdup_helper(input.name());
    Ok(())
}

pub fn convert_media_group(input: &dyn IMediaGroup, output: &mut VlcMlGroup) -> VlcResult<()> {
    output.id = input.id();

    output.nb_total_media = input.nb_total_media();
    output.nb_video = input.nb_video();
    output.nb_audio = input.nb_audio();
    output.nb_unknown = input.nb_unknown();
    output.nb_present_media = input.nb_present_media();
    output.nb_present_video = input.nb_present_video();
    output.nb_present_audio = input.nb_present_audio();
    output.nb_present_unknown = input.nb_present_unknown();

    output.nb_seen = input.nb_seen();
    output.nb_present_seen = input.nb_present_seen();

    output.duration = input.duration();

    output.creation_date = input.creation_date();
    output.last_modification_date = input.last_modification_date();

    output.name = strdup_helper(input.name());
    Ok(())
}

pub fn convert_playlist(input: &dyn IPlaylist, output: &mut VlcMlPlaylist) -> VlcResult<()> {
    output.id = input.id();

    output.nb_media = input.nb_media();
    output.nb_video = input.nb_video();
    output.nb_audio = input.nb_audio();
    output.nb_unknown = input.nb_unknown();
    output.nb_present_media = input.nb_present_media();
    output.nb_present_video = input.nb_present_video();
    output.nb_present_audio = input.nb_present_audio();
    output.nb_present_unknown = input.nb_present_unknown();

    output.creation_date = input.creation_date();

    output.duration = input.duration();
    output.nb_duration_unknown = input.nb_duration_unknown();

    output.is_read_only = input.is_read_only();
    output.is_favorite = input.is_favorite();

    output.name = strdup_helper(input.name());
    output.artwork_mrl = strdup_helper(input.artwork_mrl());

    // NOTE: mrl() must only be called when isReadOnly() is true.
    if !output.is_read_only {
        output.mrl = None;
        return Ok(());
    }

    output.mrl = strdup_helper(input.mrl());
    Ok(())
}

pub fn convert_folder(input: &dyn IFolder, output: &mut VlcMlFolder) -> VlcResult<()> {
    output.id = input.id();

    output.nb_media = input.nb_media();
    output.nb_audio = input.nb_audio();
    output.nb_video = input.nb_video();

    output.duration = input.duration();

    output.banned = input.is_banned();
    output.is_favorite = input.is_favorite();

    output.name = strdup_helper(input.name());

    match input.mrl() {
        Ok(mrl) => {
            output.mrl = strdup_helper(&mrl);
            output.present = true;
        }
        Err(DeviceRemovedError) => {
            output.mrl = None;
            output.present = false;
        }
    }

    Ok(())
}

pub fn convert_bookmark(input: &dyn IBookmark, output: &mut VlcMlBookmark) -> VlcResult<()> {
    output.name = strdup_helper(input.name());
    output.description = strdup_helper(input.description());
    output.media_id = input.media_id();
    output.time = input.time();
    Ok(())
}

/// Generic list conversion helper mirroring `ml_convert_list` in `medialibrary.h`.
pub fn ml_convert_list<From, To>(
    input: &[From],
    mut convert_one: impl FnMut(&From) -> VlcResult<To>,
) -> VlcResult<Vec<To>> {
    let mut out = Vec::with_capacity(input.len());
    for item in input {
        out.push(convert_one(item)?);
    }
    Ok(out)
}

/// Generic entity allocation + conversion helper mirroring `CreateAndConvert` in `medialibrary.h`.
pub fn create_and_convert<From: ?Sized, To: Default>(
    input: Option<&From>,
    convert_fn: impl FnOnce(&From, &mut To) -> VlcResult<()>,
) -> VlcResult<Option<To>> {
    let Some(inp) = input else {
        return Ok(None);
    };
    let mut res = To::default();
    convert_fn(inp, &mut res)?;
    Ok(Some(res))
}

/// Mirrors `MediaToInputItem(const medialibrary::IMedia* media)`.
pub fn media_to_input_item(media: Option<&dyn IMedia>) -> Option<InputItem> {
    let media = media?;
    let files = media.files();
    let main_file = files.iter().find(|f| f.file_type() == FileType::Main)?;
    let mrl = main_file.mrl().ok()?;

    let mut input_item = InputItem::new_ext(
        mrl,
        media.file_name(),
        vlc_tick_from_ms(media.duration()),
        InputItemType::File,
        InputItemNet::Unknown,
    );

    let thumbnail_status = media.thumbnail_status(ThumbnailSizeType::Thumbnail);
    // Preserves upstream check: only copies thumbnail MRL when status is Missing.
    if thumbnail_status == ThumbnailStatus::Missing {
        let thumbnail = media.thumbnail_mrl(ThumbnailSizeType::Thumbnail);
        if !thumbnail.is_empty() {
            input_item.set_artwork_url(thumbnail);
        }
    }

    match media.media_type() {
        MediaType::Unknown => {
            // Those types are not analyzed
        }
        MediaType::Video => {
            if media.sub_type() == MediaSubType::ShowEpisode {
                if let Some(episode) = media.show_episode() {
                    if let Some(show) = episode.show() {
                        input_item.set_show_name(show.title());
                    }
                }
            }
        }
        MediaType::Audio => {
            if media.sub_type() == MediaSubType::AlbumTrack {
                let album = media.album()?;
                let artist = media.artist()?;

                // From the track itself:
                input_item.set_title(media.title());
                input_item.set_disc_number(&media.disc_number().to_string());
                input_item.set_track_number(&media.track_number().to_string());

                // From the album:
                input_item.set_track_total(&album.nb_tracks().to_string());
                let album_title = album.title();
                if album_title.is_empty() {
                    input_item.set_album(UNKNOWN_ALBUM_STR);
                } else {
                    input_item.set_album(album_title);
                }

                // From the artist/albumArtist:
                input_item.set_artist(artist_name(artist.as_ref()));
                if let Some(album_artist) = album.album_artist() {
                    input_item.set_artist(artist_name(album_artist.as_ref()));
                }
            }
        }
    }

    Some(input_item)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFile {
        file_type: FileType,
        size: i64,
        mtime: i64,
        removable: bool,
        external: bool,
        mrl: Result<String, DeviceRemovedError>,
    }

    impl IFile for MockFile {
        fn file_type(&self) -> FileType {
            self.file_type
        }
        fn size(&self) -> i64 {
            self.size
        }
        fn last_modification_date(&self) -> i64 {
            self.mtime
        }
        fn is_removable(&self) -> bool {
            self.removable
        }
        fn is_external(&self) -> bool {
            self.external
        }
        fn mrl(&self) -> Result<String, DeviceRemovedError> {
            self.mrl.clone()
        }
    }

    struct MockArtist {
        id: i64,
        name: String,
    }

    impl IArtist for MockArtist {
        fn id(&self) -> i64 {
            self.id
        }
        fn name(&self) -> &str {
            &self.name
        }
        fn short_bio(&self) -> &str {
            ""
        }
        fn music_brainz_id(&self) -> &str {
            ""
        }
        fn nb_albums(&self) -> u32 {
            1
        }
        fn nb_tracks(&self) -> u32 {
            5
        }
        fn nb_present_tracks(&self) -> u32 {
            5
        }
        fn is_favorite(&self) -> bool {
            false
        }
        fn thumbnail_status(&self, _: ThumbnailSizeType) -> ThumbnailStatus {
            ThumbnailStatus::Missing
        }
        fn thumbnail_mrl(&self, _: ThumbnailSizeType) -> &str {
            ""
        }
    }

    struct MockAlbum {
        title: String,
        nb_tracks: u32,
        album_artist: Option<Arc<dyn IArtist>>,
    }

    impl IAlbum for MockAlbum {
        fn id(&self) -> i64 {
            10
        }
        fn title(&self) -> &str {
            &self.title
        }
        fn short_summary(&self) -> &str {
            ""
        }
        fn nb_tracks(&self) -> u32 {
            self.nb_tracks
        }
        fn nb_present_tracks(&self) -> u32 {
            self.nb_tracks
        }
        fn nb_discs(&self) -> u32 {
            1
        }
        fn duration(&self) -> i64 {
            180_000
        }
        fn release_year(&self) -> u32 {
            2024
        }
        fn is_favorite(&self) -> bool {
            true
        }
        fn album_artist(&self) -> Option<Arc<dyn IArtist>> {
            self.album_artist.clone()
        }
        fn thumbnail_status(&self, _: ThumbnailSizeType) -> ThumbnailStatus {
            ThumbnailStatus::Missing
        }
        fn thumbnail_mrl(&self, _: ThumbnailSizeType) -> &str {
            ""
        }
    }

    struct MockVideoTrack;
    impl IVideoTrack for MockVideoTrack {
        fn codec(&self) -> &str {
            "h264"
        }
        fn language(&self) -> &str {
            "eng"
        }
        fn description(&self) -> &str {
            ""
        }
        fn bitrate(&self) -> u32 {
            5_000_000
        }
        fn width(&self) -> u32 {
            1920
        }
        fn height(&self) -> u32 {
            1080
        }
        fn fps_num(&self) -> u32 {
            60
        }
        fn fps_den(&self) -> u32 {
            1
        }
        fn sar_num(&self) -> u32 {
            1
        }
        fn sar_den(&self) -> u32 {
            1
        }
    }

    struct MockMedia {
        id: i64,
        media_type: MediaType,
        sub_type: MediaSubType,
        title: String,
        file_name: String,
        duration_ms: i64,
        files: Vec<Arc<dyn IFile>>,
        album: Option<Arc<dyn IAlbum>>,
        artist: Option<Arc<dyn IArtist>>,
        video_tracks: Vec<Arc<dyn IVideoTrack>>,
        thumb_status: ThumbnailStatus,
        thumb_mrl: String,
    }

    impl IMedia for MockMedia {
        fn id(&self) -> i64 {
            self.id
        }
        fn media_type(&self) -> MediaType {
            self.media_type
        }
        fn sub_type(&self) -> MediaSubType {
            self.sub_type
        }
        fn release_date(&self) -> i32 {
            2024
        }
        fn duration(&self) -> i64 {
            self.duration_ms
        }
        fn is_favorite(&self) -> bool {
            false
        }
        fn play_count(&self) -> u32 {
            2
        }
        fn last_position(&self) -> f64 {
            0.5
        }
        fn last_played_date(&self) -> i64 {
            1_700_000_000
        }
        fn is_public(&self) -> bool {
            true
        }
        fn title(&self) -> &str {
            &self.title
        }
        fn file_name(&self) -> &str {
            &self.file_name
        }
        fn artist_id(&self) -> i64 {
            7
        }
        fn album_id(&self) -> i64 {
            10
        }
        fn disc_number(&self) -> i32 {
            1
        }
        fn genre_id(&self) -> i64 {
            3
        }
        fn track_number(&self) -> i32 {
            4
        }
        fn movie(&self) -> Option<Arc<dyn IMovie>> {
            None
        }
        fn show_episode(&self) -> Option<Arc<dyn IShowEpisode>> {
            None
        }
        fn album(&self) -> Option<Arc<dyn IAlbum>> {
            self.album.clone()
        }
        fn artist(&self) -> Option<Arc<dyn IArtist>> {
            self.artist.clone()
        }
        fn files(&self) -> Vec<Arc<dyn IFile>> {
            self.files.clone()
        }
        fn video_tracks(&self) -> Vec<Arc<dyn IVideoTrack>> {
            self.video_tracks.clone()
        }
        fn audio_tracks(&self) -> Vec<Arc<dyn IAudioTrack>> {
            Vec::new()
        }
        fn subtitle_tracks(&self) -> Vec<Arc<dyn ISubtitleTrack>> {
            Vec::new()
        }
        fn thumbnail_status(&self, size: ThumbnailSizeType) -> ThumbnailStatus {
            if size == ThumbnailSizeType::Thumbnail {
                self.thumb_status
            } else {
                ThumbnailStatus::Missing
            }
        }
        fn thumbnail_mrl(&self, size: ThumbnailSizeType) -> &str {
            if size == ThumbnailSizeType::Thumbnail {
                &self.thumb_mrl
            } else {
                ""
            }
        }
    }

    struct MockPlaylist {
        read_only: bool,
    }

    impl IPlaylist for MockPlaylist {
        fn id(&self) -> i64 {
            99
        }
        fn name(&self) -> &str {
            "Mix"
        }
        fn artwork_mrl(&self) -> &str {
            ""
        }
        fn mrl(&self) -> &str {
            if self.read_only {
                "file:///playlist.m3u"
            } else {
                panic!("mrl() must not be called when is_read_only is false")
            }
        }
        fn nb_media(&self) -> u32 {
            1
        }
        fn nb_video(&self) -> u32 {
            0
        }
        fn nb_audio(&self) -> u32 {
            1
        }
        fn nb_unknown(&self) -> u32 {
            0
        }
        fn nb_present_media(&self) -> u32 {
            1
        }
        fn nb_present_video(&self) -> u32 {
            0
        }
        fn nb_present_audio(&self) -> u32 {
            1
        }
        fn nb_present_unknown(&self) -> u32 {
            0
        }
        fn creation_date(&self) -> u32 {
            12345
        }
        fn duration(&self) -> i64 {
            60_000
        }
        fn nb_duration_unknown(&self) -> u32 {
            0
        }
        fn is_read_only(&self) -> bool {
            self.read_only
        }
        fn is_favorite(&self) -> bool {
            false
        }
    }

    #[test]
    fn file_device_removed_marks_not_present() {
        let removed_file = MockFile {
            file_type: FileType::Main,
            size: 4096,
            mtime: 100,
            removable: true,
            external: false,
            mrl: Err(DeviceRemovedError),
        };
        let mut out = VlcMlFile::default();
        convert_file(&removed_file, &mut out).expect("DeviceRemoved should not fail conversion");
        assert!(!out.present);
        assert!(out.mrl.is_none());
        assert!(out.removable);
        assert_eq!(out.file_type, VlcMlFileType::Main);
    }

    #[test]
    fn artist_special_ids_and_playlist_readonly_guard() {
        let unknown = MockArtist {
            id: UNKNOWN_ARTIST_ID,
            name: "Ignored".to_string(),
        };
        let various = MockArtist {
            id: VARIOUS_ARTIST_ID,
            name: "Ignored".to_string(),
        };
        let named = MockArtist {
            id: 42,
            name: "Daft Punk".to_string(),
        };
        assert_eq!(artist_name(&unknown), UNKNOWN_ARTIST_STR);
        assert_eq!(artist_name(&various), VARIOUS_ARTIST_STR);
        assert_eq!(artist_name(&named), "Daft Punk");

        let mut rw_pl = VlcMlPlaylist::default();
        convert_playlist(&MockPlaylist { read_only: false }, &mut rw_pl).unwrap();
        assert_eq!(rw_pl.mrl, None);

        let mut ro_pl = VlcMlPlaylist::default();
        convert_playlist(&MockPlaylist { read_only: true }, &mut ro_pl).unwrap();
        assert_eq!(ro_pl.mrl.as_deref(), Some("file:///playlist.m3u"));
    }

    #[test]
    fn media_conversion_and_input_item_album_track() {
        let track_artist: Arc<dyn IArtist> = Arc::new(MockArtist {
            id: 7,
            name: "Track Artist".to_string(),
        });
        let album_artist: Arc<dyn IArtist> = Arc::new(MockArtist {
            id: VARIOUS_ARTIST_ID,
            name: "ShouldNotShow".to_string(),
        });
        let album: Arc<dyn IAlbum> = Arc::new(MockAlbum {
            title: String::new(),
            nb_tracks: 12,
            album_artist: Some(album_artist),
        });
        let main_file: Arc<dyn IFile> = Arc::new(MockFile {
            file_type: FileType::Main,
            size: 1024,
            mtime: 200,
            removable: false,
            external: false,
            mrl: Ok("file:///music/track04.flac".to_string()),
        });
        let media = MockMedia {
            id: 55,
            media_type: MediaType::Audio,
            sub_type: MediaSubType::AlbumTrack,
            title: "Track Four".to_string(),
            file_name: "track04.flac".to_string(),
            duration_ms: 2500,
            files: vec![main_file],
            album: Some(album),
            artist: Some(track_artist),
            video_tracks: vec![Arc::new(MockVideoTrack)],
            thumb_status: ThumbnailStatus::Available,
            thumb_mrl: "file:///thumbs/55.jpg".to_string(),
        };

        let mut ml_media = VlcMlMedia::default();
        convert_media(&media, &mut ml_media).unwrap();
        assert_eq!(ml_media.media_type, VlcMlMediaType::Audio);
        assert_eq!(ml_media.subtype, VlcMlMediaSubtype::AlbumTrack);
        assert_eq!(
            ml_media.thumbnails[VlcMlThumbnailSize::Small as usize].status,
            VlcMlThumbnailStatus::Available
        );
        assert_eq!(
            ml_media.thumbnails[VlcMlThumbnailSize::Small as usize]
                .mrl
                .as_deref(),
            Some("file:///thumbs/55.jpg")
        );
        assert_eq!(ml_media.tracks.len(), 1);
        assert_eq!(ml_media.tracks[0].codec.as_deref(), Some("h264"));

        let item = media_to_input_item(Some(&media)).expect("valid input item");
        assert_eq!(item.uri, "file:///music/track04.flac");
        assert_eq!(item.duration, vlc_tick_from_ms(2500));
        assert_eq!(item.meta.get("album"), Some(UNKNOWN_ALBUM_STR));
        assert_eq!(item.meta.get("artist"), Some(VARIOUS_ARTIST_STR));
        assert_eq!(item.meta.get("track_total"), Some("12"));
        assert_eq!(item.meta.get("track_number"), Some("4"));
        assert_eq!(item.meta.get("disc_number"), Some("1"));
    }

    #[test]
    fn video_with_album_track_subtype_is_rejected() {
        let bad_media = MockMedia {
            id: 1,
            media_type: MediaType::Video,
            sub_type: MediaSubType::AlbumTrack,
            title: "Bad".to_string(),
            file_name: "bad.mkv".to_string(),
            duration_ms: 1000,
            files: Vec::new(),
            album: None,
            artist: None,
            video_tracks: Vec::new(),
            thumb_status: ThumbnailStatus::Missing,
            thumb_mrl: String::new(),
        };
        let mut out = VlcMlMedia::default();
        assert!(matches!(
            convert_media(&bad_media, &mut out),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
