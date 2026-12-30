//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryDataTypesTestSupport.h`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU General Public License as published by the
//! Free Software Foundation; either version 2, or (at your option) any later
//! version.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

static NEXT_TRASH_DESTINATION_SEQ: AtomicU64 = AtomicU64::new(1);

/// Input item metadata key for display name (`VLCLibraryDataTypesTestInputItemNameKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_NAME_KEY: &str = "name";
/// Input item metadata key for title (`VLCLibraryDataTypesTestInputItemTitleKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY: &str = "title";
/// Input item metadata key for artist (`VLCLibraryDataTypesTestInputItemArtistKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTIST_KEY: &str = "artist";
/// Input item metadata key for album (`VLCLibraryDataTypesTestInputItemAlbumKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ALBUM_KEY: &str = "album";
/// Input item metadata key for track number (`VLCLibraryDataTypesTestInputItemTrackNumberKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TRACK_NUMBER_KEY: &str = "trackNumber";
/// Input item metadata key for genre (`VLCLibraryDataTypesTestInputItemGenreKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_GENRE_KEY: &str = "genre";
/// Input item metadata key for copyright (`VLCLibraryDataTypesTestInputItemCopyrightKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_COPYRIGHT_KEY: &str = "copyright";
/// Input item metadata key for publisher (`VLCLibraryDataTypesTestInputItemPublisherKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_PUBLISHER_KEY: &str = "publisher";
/// Input item metadata key for language (`VLCLibraryDataTypesTestInputItemLanguageKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY: &str = "language";
/// Input item metadata key for date (`VLCLibraryDataTypesTestInputItemDateKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY: &str = "date";
/// Input item metadata key for description (`VLCLibraryDataTypesTestInputItemDescriptionKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DESCRIPTION_KEY: &str = "contentDescription";
/// Input item metadata key for director (`VLCLibraryDataTypesTestInputItemDirectorKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY: &str = "director";
/// Input item metadata key for show name (`VLCLibraryDataTypesTestInputItemShowNameKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY: &str = "showName";
/// Input item metadata key for actors (`VLCLibraryDataTypesTestInputItemActorsKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ACTORS_KEY: &str = "actors";
/// Input item metadata key for artwork URL (`VLCLibraryDataTypesTestInputItemArtworkURLKey`).
pub const VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTWORK_URL_KEY: &str = "artworkURL";

/// Media library media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media library media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Media library file role (`vlc_ml_file_type_t`).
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

/// Media library track category (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlTrackType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Subtitle = 3,
}

/// Media library file descriptor (`VLCMediaLibraryFile` / `vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryFile {
    pub mrl: String,
    pub file_url: String,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
    pub last_modification_date: i64,
}

/// Media library elementary stream track descriptor (`VLCMediaLibraryTrack` / `vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryTrack {
    pub codec: String,
    pub language: String,
    pub track_description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub number_of_audio_channels: u32,
    pub audio_sample_rate: u32,
    pub video_width: u32,
    pub video_height: u32,
    pub sar: VlcRational,
    pub fps: VlcRational,
}

/// Show episode metadata (`VLCMediaLibraryShowEpisode` / `vlc_ml_show_episode_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_number: u32,
    pub season_number: u32,
}

/// Movie metadata (`VLCMediaLibraryMovie` / `vlc_ml_movie_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMovie {
    pub summary: String,
    pub imdb_id: String,
}

/// Input item metadata fixture (`VLCInputItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    pub url: String,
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
    pub meta: VlcMeta,
}

/// Media library media item test fixture (`VLCMediaLibraryMediaItem` / `vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub media_subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMediaLibraryFile>,
    pub tracks: Vec<VlcMediaLibraryTrack>,
    pub year: i32,
    /// Duration in milliseconds.
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f32,
    pub last_played_date: i64,
    pub title: String,
    pub small_artwork_mrl: String,
    pub favorited: bool,
    pub show_episode: Option<VlcMediaLibraryShowEpisode>,
    pub movie: Option<VlcMediaLibraryMovie>,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
    pub input_item: Option<VlcInputItem>,
}

impl VlcMediaLibraryMediaItem {
    /// Returns the media duration converted to VLC microsecond ticks.
    pub const fn duration_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.duration_ms)
    }
}

/// Builds a video test media item with the requested subtype (`VLCLibraryDataTypesTestMediaItemWithSubtype`).
pub fn vlc_library_data_types_test_media_item_with_subtype(
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    vlc_library_data_types_test_media_item_with_type_and_subtype(VlcMlMediaType::Video, subtype)
}

/// Builds a video test media item with an empty title (`VLCLibraryDataTypesTestMediaItemWithEmptyTitle`).
pub fn vlc_library_data_types_test_media_item_with_empty_title(
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    build_test_media_item(VlcMlMediaType::Video, subtype, "", None, None)
        .expect("default single file URL never exceeds fixture limit")
}

/// Builds a test media item with explicit type and subtype (`VLCLibraryDataTypesTestMediaItemWithTypeAndSubtype`).
pub fn vlc_library_data_types_test_media_item_with_type_and_subtype(
    media_type: VlcMlMediaType,
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    build_test_media_item(media_type, subtype, "Media", None, None)
        .expect("default single file URL never exceeds fixture limit")
}

/// Builds a test media item populated with `VlcInputItem` metadata (`VLCLibraryDataTypesTestMediaItemWithInputMetadata`).
pub fn vlc_library_data_types_test_media_item_with_input_metadata(
    subtype: VlcMlMediaSubtype,
    metadata: Option<&HashMap<String, String>>,
) -> VlcMediaLibraryMediaItem {
    vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
        subtype,
        metadata,
        None,
    )
    .expect("default single file URL never exceeds fixture limit")
}

/// Builds a test media item populated with `VlcInputItem` metadata and up to two file URLs
/// (`VLCLibraryDataTypesTestMediaItemWithInputMetadataAndFileURLs`).
pub fn vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
    subtype: VlcMlMediaSubtype,
    metadata: Option<&HashMap<String, String>>,
    file_urls: Option<&[String]>,
) -> VlcResult<VlcMediaLibraryMediaItem> {
    let mut resolved = default_input_metadata();
    if let Some(overrides) = metadata {
        for (k, v) in overrides {
            resolved.insert(k.clone(), v.clone());
        }
    }

    let mut meta = VlcMeta::new();
    for (k, v) in &resolved {
        meta.set(k.as_str(), v.as_str());
    }

    let input_item = VlcInputItem {
        url: "file:///tmp/detail-test.mp4".to_string(),
        name: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_NAME_KEY).cloned(),
        title: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY).cloned(),
        artist: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTIST_KEY).cloned(),
        album: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ALBUM_KEY).cloned(),
        track_number: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TRACK_NUMBER_KEY)
            .cloned(),
        genre: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_GENRE_KEY).cloned(),
        copyright: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_COPYRIGHT_KEY)
            .cloned(),
        publisher: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_PUBLISHER_KEY)
            .cloned(),
        language: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY)
            .cloned(),
        date: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY).cloned(),
        content_description: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DESCRIPTION_KEY)
            .cloned(),
        director: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY)
            .cloned(),
        show_name: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY)
            .cloned(),
        actors: resolved.get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ACTORS_KEY).cloned(),
        artwork_url: resolved
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_ARTWORK_URL_KEY)
            .cloned(),
        meta,
    };

    let media_type = if subtype == VlcMlMediaSubtype::AlbumTrack {
        VlcMlMediaType::Audio
    } else {
        VlcMlMediaType::Video
    };

    build_test_media_item(
        media_type,
        subtype,
        "Detail test item",
        Some(input_item),
        file_urls,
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
    file_urls: Option<&[String]>,
) -> VlcResult<VlcMediaLibraryMediaItem> {
    let default_urls = ["file:///tmp/media.mp4".to_string()];
    let resolved_urls = file_urls.unwrap_or(&default_urls);
    if resolved_urls.len() > 2 {
        return Err(VlcError::InvalidArg(
            "Test fixture supports at most two files".to_string(),
        ));
    }

    let files = resolved_urls
        .iter()
        .enumerate()
        .map(|(index, url)| VlcMediaLibraryFile {
            mrl: url.clone(),
            file_url: url.clone(),
            file_type: if index == 0 {
                VlcMlFileType::Main
            } else {
                VlcMlFileType::Unknown
            },
            ..Default::default()
        })
        .collect();

    let tracks = vec![
        VlcMediaLibraryTrack {
            codec: "avc1".to_string(),
            track_type: VlcMlTrackType::Video,
            video_width: 1920,
            video_height: 1080,
            sar: VlcRational::new(16, 9),
            fps: VlcRational::new(24, 1),
            ..Default::default()
        },
        VlcMediaLibraryTrack {
            codec: "mp4a".to_string(),
            track_type: VlcMlTrackType::Audio,
            ..Default::default()
        },
    ];

    let show_episode = if subtype == VlcMlMediaSubtype::ShowEpisode {
        Some(VlcMediaLibraryShowEpisode {
            episode_number: 4,
            season_number: 2,
            ..Default::default()
        })
    } else {
        None
    };

    let movie = if subtype == VlcMlMediaSubtype::Movie {
        Some(VlcMediaLibraryMovie {
            summary: "Movie summary".to_string(),
            imdb_id: "tt123".to_string(),
        })
    } else {
        None
    };

    let (artist_id, album_id, genre_id, track_number, disc_number) =
        if subtype == VlcMlMediaSubtype::AlbumTrack {
            (7, 8, 9, 3, 1)
        } else {
            (0, 0, 0, 0, 0)
        };

    Ok(VlcMediaLibraryMediaItem {
        library_id: 13,
        media_type,
        media_subtype: subtype,
        files,
        tracks,
        year: 2024,
        duration_ms: 123_000,
        play_count: 2,
        progress: 0.5,
        last_played_date: 4567,
        title: title.to_string(),
        small_artwork_mrl: "file:///tmp/media.jpg".to_string(),
        favorited: true,
        show_episode,
        movie,
        artist_id,
        album_id,
        genre_id,
        track_number,
        disc_number,
        input_item,
    })
}

/// Stateful mock trash interceptor mirroring the `NSFileManager` trash test harness.
#[derive(Debug, Default)]
pub struct VlcLibraryDataTypesTestTrashState {
    trashed_source_urls: Vec<String>,
    trash_destination_urls: Vec<String>,
    trash_source_for_destination: HashMap<String, String>,
    trash_call_count: usize,
    trash_failure_call: usize,
}

impl VlcLibraryDataTypesTestTrashState {
    /// Creates an empty trash test state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Restores any previously moved files on disk and clears all recorded trash state.
    pub fn reset(&mut self) {
        for destination_url in &self.trash_destination_urls {
            if let Some(source_url) = self.trash_source_for_destination.get(destination_url) {
                if let (Some(dst_path), Some(src_path)) =
                    (file_url_to_path(destination_url), file_url_to_path(source_url))
                {
                    if dst_path.exists() {
                        let _ = fs::rename(&dst_path, &src_path);
                    }
                }
            }
        }
        self.trashed_source_urls.clear();
        self.trash_destination_urls.clear();
        self.trash_source_for_destination.clear();
        self.trash_call_count = 0;
        self.trash_failure_call = 0;
    }

    /// Configures whether the first trash call should fail.
    pub fn set_trash_failure(&mut self, should_fail: bool) {
        self.trash_failure_call = usize::from(should_fail);
    }

    /// Configures a specific 1-based trash call index to fail (`0` disables injected failures).
    pub fn set_trash_failure_on_call(&mut self, call_number: usize) {
        self.trash_failure_call = call_number;
    }

    /// Returns a snapshot of all source URLs passed to `move_item_to_trash`.
    pub fn trashed_source_urls(&self) -> Vec<String> {
        self.trashed_source_urls.clone()
    }

    /// Returns a snapshot of all destination URLs created for moved existing files.
    pub fn trash_destination_urls(&self) -> Vec<String> {
        self.trash_destination_urls.clone()
    }

    /// Simulates moving `url` to trash, returning the resulting trash URL if a local file was moved.
    pub fn move_item_to_trash(&mut self, url: &str) -> VlcResult<Option<String>> {
        self.trashed_source_urls.push(url.to_string());
        self.trash_call_count += 1;

        if self.trash_failure_call != 0 && self.trash_call_count == self.trash_failure_call {
            return Err(VlcError::Io(
                "Simulated trash failure on configured call".to_string(),
            ));
        }

        let Some(src_path) = file_url_to_path(url) else {
            return Ok(None);
        };
        if !src_path.exists() {
            return Ok(None);
        }

        let trash_dir = std::env::temp_dir().join("vlc-datatypes-test-trash");
        fs::create_dir_all(&trash_dir).map_err(|e| VlcError::Io(e.to_string()))?;

        let seq = NEXT_TRASH_DESTINATION_SEQ.fetch_add(1, Ordering::Relaxed);
        let dest_name = format!("vlc-trash-{seq}");
        let dst_path = trash_dir.join(dest_name);

        fs::rename(&src_path, &dst_path).map_err(|e| VlcError::Io(e.to_string()))?;

        let dst_url = path_to_file_url(&dst_path);
        self.trash_destination_urls.push(dst_url.clone());
        self.trash_source_for_destination
            .insert(dst_url.clone(), url.to_string());
        Ok(Some(dst_url))
    }
}

fn global_trash_state() -> &'static Mutex<VlcLibraryDataTypesTestTrashState> {
    static STATE: OnceLock<Mutex<VlcLibraryDataTypesTestTrashState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(VlcLibraryDataTypesTestTrashState::new()))
}

/// Resets the global trash test state (`VLCLibraryDataTypesTestResetTrashState`).
pub fn vlc_library_data_types_test_reset_trash_state() {
    let mut guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.reset();
}

/// Configures failure on the first global trash call (`VLCLibraryDataTypesTestSetTrashFailure`).
pub fn vlc_library_data_types_test_set_trash_failure(should_fail: bool) {
    let mut guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.set_trash_failure(should_fail);
}

/// Configures failure on the 1-based global trash call (`VLCLibraryDataTypesTestSetTrashFailureOnCall`).
pub fn vlc_library_data_types_test_set_trash_failure_on_call(call_number: usize) {
    let mut guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.set_trash_failure_on_call(call_number);
}

/// Returns recorded source URLs from the global trash state (`VLCLibraryDataTypesTestTrashedSourceURLs`).
pub fn vlc_library_data_types_test_trashed_source_urls() -> Vec<String> {
    let guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.trashed_source_urls()
}

/// Returns recorded destination URLs from the global trash state (`VLCLibraryDataTypesTestTrashDestinationURLs`).
pub fn vlc_library_data_types_test_trash_destination_urls() -> Vec<String> {
    let guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.trash_destination_urls()
}

/// Executes a mock trash operation against the global trash state (`VLCLibraryDataTypesTestMoveItemToTrash`).
pub fn vlc_library_data_types_test_move_item_to_trash(url: &str) -> VlcResult<Option<String>> {
    let mut guard = global_trash_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.move_item_to_trash(url)
}

fn file_url_to_path(url: &str) -> Option<PathBuf> {
    if let Some(rest) = url.strip_prefix("file://") {
        let path_part = rest.strip_prefix("localhost").unwrap_or(rest);
        #[cfg(windows)]
        let path_part = if path_part.starts_with('/')
            && path_part.as_bytes().get(2) == Some(&b':')
        {
            &path_part[1..]
        } else {
            path_part
        };
        if path_part.is_empty() {
            None
        } else {
            Some(PathBuf::from(path_part))
        }
    } else if url.contains("://") {
        None
    } else if url.is_empty() {
        None
    } else {
        Some(PathBuf::from(url))
    }
}

fn path_to_file_url(path: &Path) -> String {
    let normalized = path.to_string_lossy().replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_media_item_subtype_fixtures_and_tracks() {
        let episode =
            vlc_library_data_types_test_media_item_with_subtype(VlcMlMediaSubtype::ShowEpisode);
        assert_eq!(episode.library_id, 13);
        assert_eq!(episode.media_type, VlcMlMediaType::Video);
        assert_eq!(episode.title, "Media");
        assert_eq!(episode.duration_tick(), vlc_tick_from_ms(123_000));
        assert_eq!(episode.tracks.len(), 2);
        assert_eq!(episode.tracks[0].sar, VlcRational::new(16, 9));
        assert_eq!(episode.tracks[0].fps, VlcRational::new(24, 1));
        assert_eq!(
            episode.show_episode,
            Some(VlcMediaLibraryShowEpisode {
                summary: String::new(),
                tvdb_id: String::new(),
                episode_number: 4,
                season_number: 2,
            })
        );

        let movie =
            vlc_library_data_types_test_media_item_with_empty_title(VlcMlMediaSubtype::Movie);
        assert_eq!(movie.title, "");
        assert_eq!(
            movie.movie,
            Some(VlcMediaLibraryMovie {
                summary: "Movie summary".to_string(),
                imdb_id: "tt123".to_string(),
            })
        );
    }

    #[test]
    fn test_media_item_with_input_metadata_and_file_limit() {
        let mut overrides = HashMap::new();
        overrides.insert(
            VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY.to_string(),
            "Test Director".to_string(),
        );
        overrides.insert(
            VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_TITLE_KEY.to_string(),
            "Custom Title".to_string(),
        );

        let item = vlc_library_data_types_test_media_item_with_input_metadata(
            VlcMlMediaSubtype::AlbumTrack,
            Some(&overrides),
        );
        assert_eq!(item.media_type, VlcMlMediaType::Audio);
        assert_eq!(item.artist_id, 7);
        assert_eq!(item.album_id, 8);
        assert_eq!(item.genre_id, 9);
        assert_eq!(item.track_number, 3);
        assert_eq!(item.disc_number, 1);

        let input = item.input_item.expect("input_item should be populated");
        assert_eq!(input.director.as_deref(), Some("Test Director"));
        assert_eq!(input.title.as_deref(), Some("Custom Title"));
        assert_eq!(input.artist.as_deref(), Some("Detail Artist"));
        assert_eq!(
            input
                .meta
                .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_LANGUAGE_KEY),
            Some("en")
        );

        let too_many_files = vec![
            "file:///tmp/1.mp4".to_string(),
            "file:///tmp/2.mp4".to_string(),
            "file:///tmp/3.mp4".to_string(),
        ];
        let err = vlc_library_data_types_test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Unknown,
            None,
            Some(&too_many_files),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_trash_state_failure_and_nonexistent_url() {
        let mut trash = VlcLibraryDataTypesTestTrashState::new();
        trash.set_trash_failure_on_call(2);

        let first = trash
            .move_item_to_trash("file:///nonexistent/vlc_test_missing_1.mp4")
            .expect("first call should succeed");
        assert_eq!(first, None);

        let second = trash.move_item_to_trash("file:///nonexistent/vlc_test_missing_2.mp4");
        assert!(matches!(second, Err(VlcError::Io(_))));
        assert_eq!(
            trash.trashed_source_urls(),
            vec![
                "file:///nonexistent/vlc_test_missing_1.mp4".to_string(),
                "file:///nonexistent/vlc_test_missing_2.mp4".to_string(),
            ]
        );
        assert!(trash.trash_destination_urls().is_empty());

        trash.reset();
        assert!(trash.trashed_source_urls().is_empty());
        trash.set_trash_failure(true);
        assert!(trash
            .move_item_to_trash("file:///nonexistent/vlc_test_missing_3.mp4")
            .is_err());
    }

    #[test]
    fn test_trash_state_moves_and_restores_real_file() {
        let temp_dir = std::env::temp_dir().join("vlc_datatypes_test_support_unit");
        fs::create_dir_all(&temp_dir).expect("create temp dir");
        let src_path = temp_dir.join("sample_media.mp4");
        fs::write(&src_path, b"vlc-test-payload").expect("write temp file");
        let src_url = path_to_file_url(&src_path);

        let mut trash = VlcLibraryDataTypesTestTrashState::new();
        let dst_url = trash
            .move_item_to_trash(&src_url)
            .expect("move should succeed")
            .expect("existing file should yield destination URL");

        assert!(!src_path.exists());
        let dst_path = file_url_to_path(&dst_url).expect("valid destination path");
        assert!(dst_path.exists());
        assert_eq!(trash.trash_destination_urls(), vec![dst_url]);

        trash.reset();
        assert!(src_path.exists());
        assert!(!dst_path.exists());
        let _ = fs::remove_file(&src_path);
        let _ = fs::remove_dir(&temp_dir);
    }

    #[test]
    fn test_global_trash_functions() {
        vlc_library_data_types_test_reset_trash_state();
        vlc_library_data_types_test_set_trash_failure(false);
        vlc_library_data_types_test_set_trash_failure_on_call(1);
        assert!(vlc_library_data_types_test_move_item_to_trash("file:///missing/a.mp4").is_err());
        assert_eq!(
            vlc_library_data_types_test_trashed_source_urls(),
            vec!["file:///missing/a.mp4".to_string()]
        );
        assert!(vlc_library_data_types_test_trash_destination_urls().is_empty());
        vlc_library_data_types_test_reset_trash_state();
        assert!(vlc_library_data_types_test_trashed_source_urls().is_empty());
    }
}
