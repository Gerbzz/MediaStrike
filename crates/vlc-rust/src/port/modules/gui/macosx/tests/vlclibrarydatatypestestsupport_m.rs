//! Pure-Rust port of `modules/gui/macosx/tests/VLCLibraryDataTypesTestSupport.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License as published by the Free Software
//! Foundation; either version 2, or (at your option) any later version
//! (GPL-2.0-or-later; project-wide compatible with LGPL-2.1-or-later).
//!
//! Provides test fixtures for VLC media library data types (`VlcMlMedia`,
//! `VlcInputItem`, `VlcMediaLibraryMediaItem`) and deterministic trash-move
//! mocking for non-destructive file-deletion tests.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Input item metadata dictionary keys
// ---------------------------------------------------------------------------

pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_NAME_KEY: &str = "name";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY: &str = "title";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTIST_KEY: &str = "artist";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ALBUM_KEY: &str = "album";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TRACK_NUMBER_KEY: &str = "trackNumber";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_GENRE_KEY: &str = "genre";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_COPYRIGHT_KEY: &str = "copyright";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_PUBLISHER_KEY: &str = "publisher";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY: &str = "language";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY: &str = "date";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DESCRIPTION_KEY: &str = "contentDescription";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY: &str = "director";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY: &str = "showName";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ACTORS_KEY: &str = "actors";
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTWORK_URL_KEY: &str = "artworkURL";

// ---------------------------------------------------------------------------
// Media library core types mirrored from `include/vlc_media_library.h`
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    Part,
    Soundtrack,
    Subtitle,
    Playlist,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlThumbnailSize {
    Small = 0,
    Banner = 1,
}

pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlThumbnail {
    pub mrl: Option<String>,
    pub status: VlcMlThumbnailStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcMlVideoTrackInfo {
    pub height: u32,
    pub width: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcMlAudioTrackInfo {
    pub nb_channels: u32,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlSubtitleTrackInfo {
    pub encoding: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum VlcMlTrackDetails {
    #[default]
    Unknown,
    Video(VlcMlVideoTrackInfo),
    Audio(VlcMlAudioTrackInfo),
    Subtitle(VlcMlSubtitleTrackInfo),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: Option<String>,
    pub description: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub details: VlcMlTrackDetails,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlShowEpisode {
    pub summary: Option<String>,
    pub tvdb_id: Option<String>,
    pub episode_nb: u32,
    pub season_number: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMlMovie {
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcMlAlbumTrack {
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_nb: i32,
    pub disc_nb: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum VlcMlMediaSubtypeData {
    #[default]
    None,
    ShowEpisode(VlcMlShowEpisode),
    Movie(VlcMlMovie),
    AlbumTrack(VlcMlAlbumTrack),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: String,
    pub filename: Option<String>,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub is_favorite: bool,
    pub is_public: bool,
    pub subtype_data: VlcMlMediaSubtypeData,
}

// ---------------------------------------------------------------------------
// Input item & media item wrappers (`VLCInputItem` / `VLCMediaLibraryMediaItem`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<String>,
    pub genre: Option<String>,
    pub copyright: Option<String>,
    pub publisher: Option<String>,
    pub language: Option<String>,
    pub date: Option<String>,
    pub content_description: Option<String>,
    pub director: Option<String>,
    pub show_name: Option<String>,
    pub actors: Option<String>,
    pub artwork_url: Option<String>,
}

impl VlcInputItem {
    pub fn from_url(url: impl Into<String>) -> Self {
        Self {
            mrl: url.into(),
            ..Self::default()
        }
    }

    pub fn apply_metadata(&mut self, metadata: &HashMap<String, String>) {
        self.name = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_NAME_KEY).cloned();
        self.title = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY).cloned();
        self.artist = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTIST_KEY).cloned();
        self.album = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ALBUM_KEY).cloned();
        self.track_number = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TRACK_NUMBER_KEY)
            .cloned();
        self.genre = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_GENRE_KEY).cloned();
        self.copyright = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_COPYRIGHT_KEY)
            .cloned();
        self.publisher = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_PUBLISHER_KEY)
            .cloned();
        self.language = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY)
            .cloned();
        self.date = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY).cloned();
        self.content_description = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DESCRIPTION_KEY)
            .cloned();
        self.director = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY)
            .cloned();
        self.show_name = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY)
            .cloned();
        self.actors = metadata.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ACTORS_KEY).cloned();
        self.artwork_url = metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTWORK_URL_KEY)
            .cloned();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub media: VlcMlMedia,
    pub has_library_handle: bool,
    pub test_input_item: Option<VlcInputItem>,
}

impl VlcMediaLibraryMediaItem {
    pub fn init_with_media_item(media: VlcMlMedia, has_library_handle: bool) -> Self {
        Self {
            media,
            has_library_handle,
            test_input_item: None,
        }
    }

    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.test_input_item.as_ref()
    }
}

// ---------------------------------------------------------------------------
// Trash mock registry (mirrors NSFileManager swizzle + static state)
// ---------------------------------------------------------------------------

static TRASH_STATE: OnceLock<Mutex<TrashMockState>> = OnceLock::new();
static NEXT_TRASH_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub struct TrashMockState {
    trashed_source_urls: Vec<PathBuf>,
    trash_destination_urls: Vec<PathBuf>,
    trash_source_for_destination: HashMap<PathBuf, PathBuf>,
    trash_call_count: usize,
    trash_failure_call: usize,
    trash_root_override: Option<PathBuf>,
}

impl TrashMockState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_trash_root(trash_root: impl Into<PathBuf>) -> Self {
        Self {
            trash_root_override: Some(trash_root.into()),
            ..Self::default()
        }
    }

    pub fn reset(&mut self) {
        for destination_url in &self.trash_destination_urls {
            if let Some(source_url) = self.trash_source_for_destination.get(destination_url) {
                if destination_url.exists() {
                    let _ = fs::rename(destination_url, source_url);
                }
            }
        }
        self.trashed_source_urls.clear();
        self.trash_destination_urls.clear();
        self.trash_source_for_destination.clear();
        self.trash_call_count = 0;
        self.trash_failure_call = 0;
    }

    pub fn set_trash_failure(&mut self, should_fail: bool) {
        self.trash_failure_call = usize::from(should_fail);
    }

    pub fn set_trash_failure_on_call(&mut self, call_number: usize) {
        self.trash_failure_call = call_number;
    }

    pub fn trashed_source_urls(&self) -> Vec<PathBuf> {
        self.trashed_source_urls.clone()
    }

    pub fn trash_destination_urls(&self) -> Vec<PathBuf> {
        self.trash_destination_urls.clone()
    }

    pub fn move_item_to_trash(&mut self, url: &Path) -> VlcResult<Option<PathBuf>> {
        self.trashed_source_urls.push(url.to_path_buf());
        self.trash_call_count += 1;

        if self.trash_failure_call != 0 && self.trash_call_count == self.trash_failure_call {
            return Err(VlcError::Io(
                "simulated NSFileWriteUnknownError during trashItemAtURL".to_string(),
            ));
        }

        if !url.exists() {
            return Ok(None);
        }

        let trash_dir = self
            .trash_root_override
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("vlc-datatypes-test-trash"));
        if let Err(err) = fs::create_dir_all(&trash_dir) {
            return Err(VlcError::Io(format!("failed to create trash directory: {err}")));
        }

        let unique_id = NEXT_TRASH_ID.fetch_add(1, Ordering::Relaxed);
        let destination_url =
            trash_dir.join(format!("vlc-trash-{}-{unique_id}", std::process::id()));

        fs::rename(url, &destination_url)
            .map_err(|err| VlcError::Io(format!("failed to move item to trash: {err}")))?;

        self.trash_destination_urls.push(destination_url.clone());
        self.trash_source_for_destination
            .insert(destination_url.clone(), url.to_path_buf());
        Ok(Some(destination_url))
    }
}

fn global_trash_state() -> &'static Mutex<TrashMockState> {
    TRASH_STATE.get_or_init(|| Mutex::new(TrashMockState::new()))
}

pub fn vlc_library_data_types_test_reset_trash_state() {
    if let Ok(mut guard) = global_trash_state().lock() {
        guard.reset();
    }
}

pub fn vlc_library_data_types_test_set_trash_failure(should_fail: bool) {
    if let Ok(mut guard) = global_trash_state().lock() {
        guard.set_trash_failure(should_fail);
    }
}

pub fn vlc_library_data_types_test_set_trash_failure_on_call(call_number: usize) {
    if let Ok(mut guard) = global_trash_state().lock() {
        guard.set_trash_failure_on_call(call_number);
    }
}

pub fn vlc_library_data_types_test_trashed_source_urls() -> Vec<PathBuf> {
    global_trash_state()
        .lock()
        .map(|guard| guard.trashed_source_urls())
        .unwrap_or_default()
}

pub fn vlc_library_data_types_test_trash_destination_urls() -> Vec<PathBuf> {
    global_trash_state()
        .lock()
        .map(|guard| guard.trash_destination_urls())
        .unwrap_or_default()
}

pub fn vlc_library_data_types_test_move_item_to_trash(url: &Path) -> VlcResult<Option<PathBuf>> {
    let mut guard = global_trash_state()
        .lock()
        .map_err(|_| VlcError::Generic("trash state mutex poisoned".to_string()))?;
    guard.move_item_to_trash(url)
}

// ---------------------------------------------------------------------------
// Media item fixture builders
// ---------------------------------------------------------------------------

pub fn vlc_library_data_types_test_media_item_with_subtype(
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    vlc_library_data_types_test_media_item_with_type_and_subtype(VlcMlMediaType::Video, subtype)
}

pub fn vlc_library_data_types_test_media_item_with_empty_title(
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    build_test_media_item(VlcMlMediaType::Video, subtype, "", None, &["file:///tmp/media.mp4"])
        .expect("default single-file fixture never exceeds two files")
}

pub fn vlc_library_data_types_test_media_item_with_type_and_subtype(
    media_type: VlcMlMediaType,
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    build_test_media_item(media_type, subtype, "Media", None, &["file:///tmp/media.mp4"])
        .expect("default single-file fixture never exceeds two files")
}

pub fn vlc_library_data_types_test_media_item_with_input_metadata(
    subtype: VlcMlMediaSubtype,
    metadata: Option<&HashMap<String, String>>,
) -> VlcMediaLibraryMediaItem {
    vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(subtype, metadata, None)
        .expect("default single-file fixture never exceeds two files")
}

pub fn vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
    subtype: VlcMlMediaSubtype,
    metadata: Option<&HashMap<String, String>>,
    file_urls: Option<&[&str]>,
) -> VlcResult<VlcMediaLibraryMediaItem> {
    let mut resolved = default_input_metadata();
    if let Some(overrides) = metadata {
        for (key, value) in overrides {
            resolved.insert(key.clone(), value.clone());
        }
    }

    let mut input_item = VlcInputItem::from_url("file:///tmp/detail-test.mp4");
    input_item.apply_metadata(&resolved);

    let media_type = if subtype == VlcMlMediaSubtype::AlbumTrack {
        VlcMlMediaType::Audio
    } else {
        VlcMlMediaType::Video
    };

    let resolved_urls = file_urls.unwrap_or(&["file:///tmp/media.mp4"]);
    build_test_media_item(
        media_type,
        subtype,
        "Detail test item",
        Some(input_item),
        resolved_urls,
    )
}

fn default_input_metadata() -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_NAME_KEY.to_string(),
        "Detail test item".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY.to_string(),
        "Detail test item".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTIST_KEY.to_string(),
        "Detail Artist".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ALBUM_KEY.to_string(),
        "Detail Album".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TRACK_NUMBER_KEY.to_string(),
        "1".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_GENRE_KEY.to_string(),
        "Detail Genre".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_COPYRIGHT_KEY.to_string(),
        "Detail Copyright".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_PUBLISHER_KEY.to_string(),
        "Detail Publisher".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY.to_string(),
        "en".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DESCRIPTION_KEY.to_string(),
        "Detail Description".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ACTORS_KEY.to_string(),
        "Detail Actor".to_string(),
    );
    map.insert(
        VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTWORK_URL_KEY.to_string(),
        "file:///tmp/detail-test.jpg".to_string(),
    );
    map
}

fn build_test_media_item(
    media_type: VlcMlMediaType,
    subtype: VlcMlMediaSubtype,
    title: &str,
    input_item: Option<VlcInputItem>,
    file_urls: &[&str],
) -> VlcResult<VlcMediaLibraryMediaItem> {
    if file_urls.len() > 2 {
        return Err(VlcError::InvalidArg(
            "Test fixture supports at most two files".to_string(),
        ));
    }

    let files: Vec<VlcMlFile> = file_urls
        .iter()
        .enumerate()
        .map(|(index, mrl)| VlcMlFile {
            mrl: (*mrl).to_string(),
            file_type: if index == 0 {
                VlcMlFileType::Main
            } else {
                VlcMlFileType::Unknown
            },
            ..VlcMlFile::default()
        })
        .collect();

    let tracks = vec![
        VlcMlMediaTrack {
            codec: "avc1".to_string(),
            track_type: VlcMlTrackType::Video,
            details: VlcMlTrackDetails::Video(VlcMlVideoTrackInfo {
                width: 1920,
                height: 1080,
                sar_num: 16,
                sar_den: 9,
                fps_num: 24,
                fps_den: 1,
            }),
            ..VlcMlMediaTrack::default()
        },
        VlcMlMediaTrack {
            codec: "mp4a".to_string(),
            track_type: VlcMlTrackType::Audio,
            details: VlcMlTrackDetails::Audio(VlcMlAudioTrackInfo::default()),
            ..VlcMlMediaTrack::default()
        },
    ];

    let subtype_data = match subtype {
        VlcMlMediaSubtype::ShowEpisode => VlcMlMediaSubtypeData::ShowEpisode(VlcMlShowEpisode {
            episode_nb: 4,
            season_number: 2,
            ..VlcMlShowEpisode::default()
        }),
        VlcMlMediaSubtype::Movie => VlcMlMediaSubtypeData::Movie(VlcMlMovie {
            summary: Some("Movie summary".to_string()),
            imdb_id: Some("tt123".to_string()),
        }),
        VlcMlMediaSubtype::AlbumTrack => VlcMlMediaSubtypeData::AlbumTrack(VlcMlAlbumTrack {
            artist_id: 7,
            album_id: 8,
            genre_id: 9,
            track_nb: 3,
            disc_nb: 1,
        }),
        VlcMlMediaSubtype::Unknown => VlcMlMediaSubtypeData::None,
    };

    let mut thumbnails = [VlcMlThumbnail::default(), VlcMlThumbnail::default()];
    thumbnails[VlcMlThumbnailSize::Small as usize].mrl =
        Some("file:///tmp/media.jpg".to_string());

    let media = VlcMlMedia {
        id: 13,
        media_type,
        subtype,
        files,
        tracks,
        year: 2024,
        duration_ms: 123_000,
        playcount: 2,
        progress: 0.5,
        last_played_date: 4567,
        title: title.to_string(),
        filename: None,
        thumbnails,
        is_favorite: true,
        is_public: false,
        subtype_data,
    };

    let mut item = VlcMediaLibraryMediaItem::init_with_media_item(media, true);
    item.test_input_item = input_item;
    Ok(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_builds_subtypes_and_tracks() {
        let movie = vlc_library_data_types_test_media_item_with_subtype(VlcMlMediaSubtype::Movie);
        assert_eq!(movie.media.id, 13);
        assert_eq!(movie.media.media_type, VlcMlMediaType::Video);
        assert_eq!(movie.media.title, "Media");
        assert_eq!(movie.media.duration_ms, 123_000);
        assert_eq!(movie.media.tracks.len(), 2);
        assert_eq!(movie.media.tracks[0].codec, "avc1");
        assert_eq!(
            movie.media.subtype_data,
            VlcMlMediaSubtypeData::Movie(VlcMlMovie {
                summary: Some("Movie summary".to_string()),
                imdb_id: Some("tt123".to_string()),
            })
        );
        assert!(movie.input_item().is_none());

        let empty =
            vlc_library_data_types_test_media_item_with_empty_title(VlcMlMediaSubtype::ShowEpisode);
        assert_eq!(empty.media.title, "");
        assert_eq!(
            empty.media.subtype_data,
            VlcMlMediaSubtypeData::ShowEpisode(VlcMlShowEpisode {
                summary: None,
                tvdb_id: None,
                episode_nb: 4,
                season_number: 2,
            })
        );
    }

    #[test]
    fn fixture_input_metadata_overrides_and_file_limit() {
        let mut overrides = HashMap::new();
        overrides.insert(
            VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY.to_string(),
            "Custom Director".to_string(),
        );
        overrides.insert(
            VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY.to_string(),
            "Override Title".to_string(),
        );

        let item = vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::AlbumTrack,
            Some(&overrides),
            Some(&["file:///tmp/one.mp3", "file:///tmp/two.mp3"]),
        )
        .expect("two file URLs should succeed");

        assert_eq!(item.media.media_type, VlcMlMediaType::Audio);
        assert_eq!(item.media.files.len(), 2);
        assert_eq!(item.media.files[0].file_type, VlcMlFileType::Main);
        assert_eq!(item.media.files[1].file_type, VlcMlFileType::Unknown);

        let input = item.input_item().expect("input_item should be populated");
        assert_eq!(input.title.as_deref(), Some("Override Title"));
        assert_eq!(input.director.as_deref(), Some("Custom Director"));
        assert_eq!(input.artist.as_deref(), Some("Detail Artist"));
        assert!(input.date.is_none());

        let err = vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Unknown,
            None,
            Some(&["file:///a", "file:///b", "file:///c"]),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn trash_mock_handles_missing_files_failures_and_restore() {
        let unique = NEXT_TRASH_ID.fetch_add(1, Ordering::Relaxed);
        let test_dir = std::env::temp_dir().join(format!(
            "vlc-datatypes-unit-{}-{unique}",
            std::process::id()
        ));
        let trash_root = test_dir.join("trash");
        fs::create_dir_all(&test_dir).expect("create temp test dir");

        let mut state = TrashMockState::with_trash_root(&trash_root);

        // Missing file succeeds with None destination.
        let missing = test_dir.join("does-not-exist.mp4");
        assert_eq!(state.move_item_to_trash(&missing).unwrap(), None);

        // Simulated failure on call #2.
        state.set_trash_failure_on_call(2);
        let existing = test_dir.join("sample.mp4");
        fs::write(&existing, b"vlc-test").expect("write temp media");
        assert!(state.move_item_to_trash(&existing).is_err());
        assert!(existing.exists());

        // Subsequent call #3 succeeds and moves the file.
        let dest = state
            .move_item_to_trash(&existing)
            .expect("third call should succeed")
            .expect("existing file should yield destination");
        assert!(!existing.exists());
        assert!(dest.exists());
        assert_eq!(state.trashed_source_urls().len(), 3);
        assert_eq!(state.trash_destination_urls(), vec![dest.clone()]);

        // Reset restores moved file back to its original path and clears state.
        state.reset();
        assert!(existing.exists());
        assert!(!dest.exists());
        assert!(state.trashed_source_urls().is_empty());
        assert!(state.trash_destination_urls().is_empty());

        let _ = fs::remove_dir_all(&test_dir);
    }
}
