//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibraryDataTypesTest.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/tests/VLCLibraryDataTypesTest.m` (along with
//!   contracts and test fixtures from `modules/gui/macosx/library/VLCLibraryDataTypes.h`,
//!   `modules/gui/macosx/library/VLCLibraryDataTypes.m`, and
//!   `modules/gui/macosx/tests/VLCLibraryDataTypesTestSupport.h`/`.m`).
//! - Copyright (C) 2019-2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>,
//!   Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::prelude::*;

// ============================================================================
// Core Media Library Enums & Raw C-Mirror Structs (`vlc_media_library.h`)
// ============================================================================

pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;

pub const VLC_ML_THUMBNAIL_SMALL: usize = 0;
pub const VLC_ML_THUMBNAIL_BANNER: usize = 1;
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

pub const K_VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID_KEY: &str =
    "VLCMediaLibraryMediaItemLibraryID";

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

pub const VLC_MEDIA_LIBRARY_8K_HEIGHT: u32 = 4320;
pub const VLC_MEDIA_LIBRARY_4K_HEIGHT: u32 = 2160;
pub const VLC_MEDIA_LIBRARY_1080P_HEIGHT: u32 = 1080;
pub const VLC_MEDIA_LIBRARY_540P_HEIGHT: u32 = 540;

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
}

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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlThumbnailT {
    pub psz_mrl: Option<String>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlFileT {
    pub psz_mrl: Option<String>,
    pub i_last_modification_date: i64,
    pub i_type: VlcMlFileType,
    pub b_external: bool,
    pub b_removable: bool,
    pub b_present: bool,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlMediaTrackAudioT {
    pub i_nb_channels: u32,
    pub i_sample_rate: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlMediaTrackVideoT {
    pub i_width: u32,
    pub i_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_fps_num: u32,
    pub i_fps_den: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlMediaTrackT {
    pub psz_codec: Option<String>,
    pub psz_language: Option<String>,
    pub psz_description: Option<String>,
    pub i_type: VlcMlTrackType,
    pub i_bitrate: u32,
    pub a: VlcMlMediaTrackAudioT,
    pub v: VlcMlMediaTrackVideoT,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlShowEpisodeT {
    pub psz_summary: Option<String>,
    pub psz_tvdb_id: Option<String>,
    pub i_episode_nb: u32,
    pub i_season_number: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlMovieT {
    pub psz_summary: Option<String>,
    pub psz_imdb_id: Option<String>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlAlbumTrackT {
    pub i_artist_id: i64,
    pub i_album_id: i64,
    pub i_genre_id: i64,
    pub i_track_nb: i32,
    pub i_disc_nb: i32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlArtistT {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_shortbio: Option<String>,
    pub psz_mb_id: Option<String>,
    pub i_nb_album: u32,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub b_is_favorite: bool,
    pub thumbnails: [VlcMlThumbnailT; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlAlbumT {
    pub i_id: i64,
    pub psz_title: Option<String>,
    pub psz_summary: Option<String>,
    pub psz_artist: Option<String>,
    pub i_artist_id: i64,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub i_duration: i64,
    pub i_year: u32,
    pub b_is_favorite: bool,
    pub thumbnails: [VlcMlThumbnailT; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlGenreT {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_tracks: u32,
    pub b_is_favorite: bool,
    pub thumbnails: [VlcMlThumbnailT; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlShowT {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_summary: Option<String>,
    pub psz_artwork_mrl: Option<String>,
    pub psz_tvdb_id: Option<String>,
    pub i_release_year: u32,
    pub i_nb_episodes: u32,
    pub i_nb_seasons: u32,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlGroupT {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub i_nb_total_media: usize,
    pub i_nb_video: usize,
    pub i_nb_audio: usize,
    pub i_nb_unknown: usize,
    pub i_nb_present_media: usize,
    pub i_nb_present_video: usize,
    pub i_nb_present_audio: usize,
    pub i_nb_present_unknown: usize,
    pub i_nb_seen: usize,
    pub i_nb_present_seen: usize,
    pub i_duration: i64,
    pub i_creation_date: i64,
    pub i_last_modification_date: i64,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlPlaylistT {
    pub i_id: i64,
    pub psz_name: Option<String>,
    pub psz_mrl: Option<String>,
    pub psz_artwork_mrl: Option<String>,
    pub i_nb_media: u32,
    pub i_nb_audio: u32,
    pub i_nb_video: u32,
    pub i_nb_unknown: u32,
    pub i_nb_present_media: u32,
    pub i_nb_present_audio: u32,
    pub i_nb_present_video: u32,
    pub i_nb_present_unknown: u32,
    pub i_duration: i64,
    pub i_nb_duration_unknown: u32,
    pub i_creation_date: i64,
    pub b_is_read_only: bool,
    pub b_is_favorite: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcMlMediaT {
    pub i_id: i64,
    pub i_type: VlcMlMediaType,
    pub i_subtype: VlcMlMediaSubtype,
    pub p_files: Vec<VlcMlFileT>,
    pub p_tracks: Vec<VlcMlMediaTrackT>,
    pub i_year: i32,
    pub i_duration: i64,
    pub i_playcount: u32,
    pub f_progress: f32,
    pub i_last_played_date: i64,
    pub psz_title: Option<String>,
    pub b_is_favorite: bool,
    pub thumbnails: [VlcMlThumbnailT; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub show_episode: VlcMlShowEpisodeT,
    pub movie: VlcMlMovieT,
    pub album_track: VlcMlAlbumTrackT,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMlFolderT {
    pub psz_mrl: Option<String>,
    pub b_present: bool,
    pub b_banned: bool,
}

// ============================================================================
// URL, String, Codec & Time Helpers
// ============================================================================

fn to_ns_str(opt: Option<&str>) -> String {
    opt.unwrap_or("").to_string()
}

/// Formats milliseconds as `h:mm:ss` / `mm:ss`, or `"--:--"` when `<= 0`.
pub fn string_with_time_from_milliseconds(ms: i64) -> String {
    if ms <= 0 {
        return "--:--".to_string();
    }
    let ticks = vlc_tick_from_ms(ms);
    let total_secs = sec_from_vlc_tick(ticks).max(0) as u64;
    let seconds = total_secs % 60;
    let minutes = (total_secs / 60) % 60;
    let hours = total_secs / 3600;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// Percent-decodes a URI string, matching `vlc_uri_decode`.
pub fn vlc_uri_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parses an MRL/URL string with `NSURL`-like validation for `file://`, `http://`, `https://`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcUrl {
    raw: String,
}

impl VlcUrl {
    pub fn from_string(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains('[') && !trimmed.contains(']') {
            return None;
        }
        let scheme_pos = trimmed.find("://")?;
        let scheme = &trimmed[..scheme_pos];
        if scheme.is_empty()
            || !scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'-' || b == b'.')
        {
            return None;
        }
        Some(Self {
            raw: trimmed.to_string(),
        })
    }

    pub fn file_url_with_path(path: &str) -> Self {
        let mut encoded = String::with_capacity(path.len() + 8);
        encoded.push_str("file://");
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
                encoded.push(byte as char);
            } else {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
        Self { raw: encoded }
    }

    pub fn absolute_string(&self) -> &str {
        &self.raw
    }

    pub fn is_file_url(&self) -> bool {
        self.raw.starts_with("file://")
    }

    pub fn path(&self) -> String {
        if let Some(rest) = self.raw.strip_prefix("file://") {
            vlc_uri_decode(rest)
        } else {
            self.raw.clone()
        }
    }
}

/// Maps VLC FourCC codec names to human-readable descriptions (`vlc_fourcc_GetDescription`).
pub fn readable_codec_name_for_fourcc(codec: &str) -> String {
    let lower = codec.to_ascii_lowercase();
    match lower.as_str() {
        "avc1" | "h264" | "x264" => "H264 - MPEG-4 AVC (part 10)".to_string(),
        "mp4a" | "aac " => "MPEG AAC Audio".to_string(),
        "hevc" | "hvc1" | "hev1" => "MPEG-H Part2/HEVC (H.265)".to_string(),
        "mp4v" => "MPEG-4 Video".to_string(),
        "mpgv" => "MPEG-1/2 Video".to_string(),
        "mpga" => "MPEG Audio layer 1/2".to_string(),
        "mp3 " => "MPEG Audio layer 1/2/3".to_string(),
        "opus" => "Opus Audio".to_string(),
        "vorb" => "Vorbis Audio".to_string(),
        "flac" => "FLAC (Free Lossless Audio Codec)".to_string(),
        "vp80" => "Google/On2's VP8 Video".to_string(),
        "vp90" => "Google/On2's VP9 Video".to_string(),
        "av01" => "AOMedia's AV1 Video".to_string(),
        "" => String::new(),
        _ => codec.to_string(),
    }
}

// ============================================================================
// Test Harness / Mock AppKit, Trash, VFS & InputItem State
// ============================================================================

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcInputItem {
    pub metadata: HashMap<String, String>,
    pub artist_override: Option<String>,
}

impl VlcInputItem {
    pub fn show_name(&self) -> Option<&str> {
        self.metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY)
            .map(String::as_str)
    }

    pub fn director(&self) -> Option<&str> {
        self.metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY)
            .map(String::as_str)
    }

    pub fn date(&self) -> Option<&str> {
        self.metadata
            .get(VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY)
            .map(String::as_str)
    }
}

/// Deterministic virtual test environment replacing AppKit, `NSFileManager` trash
/// swizzling, `VLCLibraryNameCache`, and `VLCLibraryController` reload tracking.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryTestContext {
    pub existing_files: BTreeSet<String>,
    pub trashed_source_urls: Vec<VlcUrl>,
    pub trash_destination_urls: Vec<VlcUrl>,
    pub trash_source_for_destination: HashMap<String, String>,
    pub trash_call_count: usize,
    pub trash_failure_call: usize,
    pub revealed_urls: Vec<VlcUrl>,
    pub did_reload: bool,
    pub cached_artist_name: Option<String>,
    pub known_media_items: HashMap<i64, VlcMediaLibraryMediaItem>,
    pub known_genres: HashMap<i64, VlcMediaLibraryGenre>,
    pub next_trash_seq: usize,
}

impl VlcLibraryTestContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset_appkit_state(&mut self) {
        self.revealed_urls.clear();
        self.did_reload = false;
    }

    pub fn reset_trash_state(&mut self) {
        for dest in self.trash_destination_urls.drain(..) {
            if self.existing_files.remove(&dest.path())
                && let Some(src) = self.trash_source_for_destination.get(&dest.path())
            {
                self.existing_files.insert(src.clone());
            }
        }
        self.trashed_source_urls.clear();
        self.trash_source_for_destination.clear();
        self.trash_call_count = 0;
        self.trash_failure_call = 0;
    }

    pub fn set_trash_failure(&mut self, should_fail: bool) {
        self.trash_failure_call = if should_fail { 1 } else { 0 };
    }

    pub fn set_trash_failure_on_call(&mut self, call_number: usize) {
        self.trash_failure_call = call_number;
    }

    pub fn create_file(&mut self, path: &str) -> bool {
        self.existing_files.insert(path.to_string());
        true
    }

    pub fn remove_file(&mut self, path: &str) {
        self.existing_files.remove(path);
    }

    pub fn file_exists(&self, path: &str) -> bool {
        self.existing_files.contains(path)
    }

    pub fn activate_file_viewer_selecting_urls(&mut self, urls: &[VlcUrl]) {
        self.revealed_urls.extend(urls.iter().cloned());
    }

    pub fn reload_media_library_folders(&mut self) {
        self.did_reload = true;
    }

    pub fn trash_item_at_url(&mut self, url: &VlcUrl) -> VlcResult<Option<VlcUrl>> {
        self.trashed_source_urls.push(url.clone());
        self.trash_call_count += 1;

        if self.trash_failure_call != 0 && self.trash_call_count == self.trash_failure_call {
            return Err(VlcError::Io("simulated trash failure".to_string()));
        }

        let src_path = url.path();
        if !self.existing_files.contains(&src_path) {
            return Ok(None);
        }

        self.existing_files.remove(&src_path);
        self.next_trash_seq += 1;
        let dest_path = format!("/tmp/vlc-datatypes-test-trash/item-{}", self.next_trash_seq);
        self.existing_files.insert(dest_path.clone());
        let dest_url = VlcUrl::file_url_with_path(&dest_path);
        self.trash_destination_urls.push(dest_url.clone());
        self.trash_source_for_destination
            .insert(dest_path, src_path);
        Ok(Some(dest_url))
    }
}

// ============================================================================
// Traits Mirroring `VLCLocallyManipulableItemProtocol` & `VLCMediaLibraryItemProtocol`
// ============================================================================

pub trait VlcLocallyManipulableItem {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext);
    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext);
}

pub trait VlcMediaLibraryItem: VlcLocallyManipulableItem {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> String;
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.media_items().into_iter().next()
    }

    fn enumerate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        for item in &self.media_items() {
            let mut stop = false;
            media_item_block(item, &mut stop);
            if stop {
                break;
            }
        }
    }

    fn iterate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        self.enumerate_media_items_with_block(|item, _| media_item_block(item));
    }

    fn favorited(&self) -> bool {
        let mut all_favorited = true;
        let mut has_items = false;
        self.iterate_media_items_with_block(|item| {
            has_items = true;
            if !item.favorited {
                all_favorited = false;
            }
        });
        has_items && all_favorited
    }
}

// ============================================================================
// Data Type Implementations (`VLCLibraryDataTypes.m`)
// ============================================================================

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
    pub last_modification_date: i64,
}

impl VlcMediaLibraryFile {
    pub fn from_raw(p_file: Option<&VlcMlFileT>) -> Self {
        match p_file {
            Some(f) => Self {
                mrl: to_ns_str(f.psz_mrl.as_deref()),
                file_type: f.i_type,
                external: f.b_external,
                removable: f.b_removable,
                present: f.b_present,
                last_modification_date: f.i_last_modification_date,
            },
            None => Self {
                mrl: String::new(),
                file_type: VlcMlFileType::Unknown,
                external: false,
                removable: false,
                present: false,
                last_modification_date: 0,
            },
        }
    }

    pub fn file_url(&self) -> Option<VlcUrl> {
        VlcUrl::from_string(&self.mrl)
    }

    pub fn readable_file_type(&self) -> &'static str {
        match self.file_type {
            VlcMlFileType::Main => "Main",
            VlcMlFileType::Part => "Part",
            VlcMlFileType::Playlist => "Playlist",
            VlcMlFileType::Subtitle => "Subtitle",
            VlcMlFileType::Soundtrack => "Soundtrack",
            VlcMlFileType::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryTrack {
    pub codec: String,
    pub language: String,
    pub track_description: String,
    pub resolution_label: Option<String>,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub number_of_audio_channels: u32,
    pub audio_sample_rate: u32,
    pub video_height: u32,
    pub video_width: u32,
    pub source_aspect_ratio: u32,
    pub source_aspect_ratio_denominator: u32,
    pub frame_rate: u32,
    pub frame_rate_denominator: u32,
}

impl VlcMediaLibraryTrack {
    pub fn from_raw(p_track: Option<&VlcMlMediaTrackT>) -> Self {
        let Some(t) = p_track else {
            return Self {
                codec: String::new(),
                language: String::new(),
                track_description: String::new(),
                resolution_label: None,
                track_type: VlcMlTrackType::Unknown,
                bitrate: 0,
                number_of_audio_channels: 0,
                audio_sample_rate: 0,
                video_height: 0,
                video_width: 0,
                source_aspect_ratio: 0,
                source_aspect_ratio_denominator: 0,
                frame_rate: 0,
                frame_rate_denominator: 0,
            };
        };

        let resolution_label = if t.i_type == VlcMlTrackType::Video {
            let real_height = t.v.i_width.min(t.v.i_height) as f64;
            let real_width = t.v.i_width.max(t.v.i_height) as f64;
            let ratio_16_9 = 16.0 / 9.0;

            if real_height >= VLC_MEDIA_LIBRARY_8K_HEIGHT as f64
                || real_width >= (VLC_MEDIA_LIBRARY_8K_HEIGHT as f64) * ratio_16_9
            {
                Some("8K".to_string())
            } else if real_height >= VLC_MEDIA_LIBRARY_4K_HEIGHT as f64
                || real_width >= (VLC_MEDIA_LIBRARY_4K_HEIGHT as f64) * ratio_16_9
            {
                Some("4K".to_string())
            } else if real_height >= VLC_MEDIA_LIBRARY_1080P_HEIGHT as f64
                || real_width >= (VLC_MEDIA_LIBRARY_1080P_HEIGHT as f64) * ratio_16_9
            {
                Some("HD".to_string())
            } else if real_height >= VLC_MEDIA_LIBRARY_540P_HEIGHT as f64
                || real_width >= (VLC_MEDIA_LIBRARY_540P_HEIGHT as f64) * ratio_16_9
            {
                Some("SD".to_string())
            } else {
                None
            }
        } else {
            None
        };

        Self {
            codec: to_ns_str(t.psz_codec.as_deref()),
            language: to_ns_str(t.psz_language.as_deref()),
            track_description: to_ns_str(t.psz_description.as_deref()),
            resolution_label,
            track_type: t.i_type,
            bitrate: t.i_bitrate,
            number_of_audio_channels: t.a.i_nb_channels,
            audio_sample_rate: t.a.i_sample_rate,
            video_height: t.v.i_height,
            video_width: t.v.i_width,
            source_aspect_ratio: t.v.i_sar_num,
            source_aspect_ratio_denominator: t.v.i_sar_den,
            frame_rate: t.v.i_fps_num,
            frame_rate_denominator: t.v.i_fps_den,
        }
    }

    pub fn readable_codec_name(&self) -> String {
        readable_codec_name_for_fourcc(&self.codec)
    }

    pub fn readable_track_type(&self) -> &'static str {
        match self.track_type {
            VlcMlTrackType::Audio => "Audio",
            VlcMlTrackType::Video => "Video",
            VlcMlTrackType::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryShowEpisode {
    pub summary: String,
    pub tvdb_id: String,
    pub episode_number: u32,
    pub season_number: u32,
}

impl VlcMediaLibraryShowEpisode {
    pub fn from_raw(p_episode: Option<&VlcMlShowEpisodeT>) -> Self {
        match p_episode {
            Some(ep) => Self {
                summary: to_ns_str(ep.psz_summary.as_deref()),
                tvdb_id: to_ns_str(ep.psz_tvdb_id.as_deref()),
                episode_number: ep.i_episode_nb,
                season_number: ep.i_season_number,
            },
            None => Self::default(),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryMovie {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub display_string: Option<String>,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub duration_string: Option<String>,
    pub summary: Option<String>,
    pub imdb_id: Option<String>,
}

impl VlcMediaLibraryMovie {
    pub fn from_raw(p_media: Option<&VlcMlMediaT>) -> Self {
        let Some(media) = p_media else {
            return Self::default();
        };
        let small_mrl = media.thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl.clone();
        let display = to_ns_str(media.psz_title.as_deref());
        Self {
            library_id: media.i_id,
            small_artwork_generated: small_mrl.is_some(),
            small_artwork_mrl: small_mrl,
            display_string: Some(display.clone()),
            primary_detail_string: Some(display),
            secondary_detail_string: Some(String::new()),
            duration_string: Some(string_with_time_from_milliseconds(media.i_duration)),
            summary: Some(to_ns_str(media.movie.psz_summary.as_deref())),
            imdb_id: Some(to_ns_str(media.movie.psz_imdb_id.as_deref())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub name: String,
    pub short_biography: String,
    pub music_brainz_id: String,
    pub number_of_albums: u32,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub favorited: bool,
    pub relationship_albums: Vec<VlcMediaLibraryAlbum>,
}

impl VlcMediaLibraryArtist {
    pub fn from_raw(p_artist: Option<&VlcMlArtistT>) -> Self {
        let Some(a) = p_artist else {
            return Self {
                library_id: 0,
                small_artwork_generated: false,
                small_artwork_mrl: None,
                name: String::new(),
                short_biography: String::new(),
                music_brainz_id: String::new(),
                number_of_albums: 0,
                number_of_tracks: 0,
                number_of_present_tracks: 0,
                favorited: false,
                relationship_albums: Vec::new(),
            };
        };
        let small_mrl = a.thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl.clone();
        Self {
            library_id: a.i_id,
            small_artwork_generated: small_mrl.is_some(),
            small_artwork_mrl: small_mrl,
            name: to_ns_str(a.psz_name.as_deref()),
            short_biography: to_ns_str(a.psz_shortbio.as_deref()),
            music_brainz_id: to_ns_str(a.psz_mb_id.as_deref()),
            number_of_albums: a.i_nb_album,
            number_of_tracks: a.i_nb_tracks,
            number_of_present_tracks: a.i_nb_present_tracks,
            favorited: a.b_is_favorite,
            relationship_albums: Vec::new(),
        }
    }

    pub fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Artist".to_string()
        } else {
            self.name.clone()
        }
    }

    pub fn duration_string(&self) -> String {
        let album_str = if self.number_of_albums == 1 {
            "1 album".to_string()
        } else {
            format!("{} albums", self.number_of_albums)
        };
        let song_str = if self.number_of_tracks == 1 {
            "1 song".to_string()
        } else {
            format!("{} songs", self.number_of_tracks)
        };
        format!("{album_str}, {song_str}")
    }

    pub fn genre_string(&self) -> String {
        String::new()
    }

    pub fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Artist
    }

    pub fn albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        self.relationship_albums.clone()
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryArtist {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.relationship_albums
            .iter()
            .flat_map(|album| album.media_items())
            .collect()
    }

    fn enumerate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut should_stop = false;
        for album in self.albums() {
            if should_stop {
                break;
            }
            album.enumerate_media_items_with_block(|item, stop| {
                if should_stop {
                    *stop = true;
                    return;
                }
                media_item_block(item, stop);
                if *stop {
                    should_stop = true;
                }
            });
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub title: String,
    pub summary: String,
    pub artist_name: String,
    pub artist_id: i64,
    pub number_of_tracks: u32,
    pub number_of_present_tracks: u32,
    pub duration: i64,
    pub year: u32,
    pub favorited: bool,
    pub relationship_media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryAlbum {
    pub fn from_raw(p_album: Option<&VlcMlAlbumT>) -> Self {
        let Some(a) = p_album else {
            return Self {
                library_id: 0,
                small_artwork_generated: false,
                small_artwork_mrl: None,
                title: String::new(),
                summary: String::new(),
                artist_name: String::new(),
                artist_id: 0,
                number_of_tracks: 0,
                number_of_present_tracks: 0,
                duration: 0,
                year: 0,
                favorited: false,
                relationship_media_items: Vec::new(),
            };
        };
        let small_mrl = a.thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl.clone();
        Self {
            library_id: a.i_id,
            small_artwork_generated: small_mrl.is_some(),
            small_artwork_mrl: small_mrl,
            title: to_ns_str(a.psz_title.as_deref()),
            summary: to_ns_str(a.psz_summary.as_deref()),
            artist_name: to_ns_str(a.psz_artist.as_deref()),
            artist_id: a.i_artist_id,
            number_of_tracks: a.i_nb_tracks,
            number_of_present_tracks: a.i_nb_present_tracks,
            duration: a.i_duration,
            year: a.i_year,
            favorited: a.b_is_favorite,
            relationship_media_items: Vec::new(),
        }
    }

    pub fn display_string(&self) -> String {
        if self.title.is_empty() {
            "Unknown Album".to_string()
        } else {
            self.title.clone()
        }
    }

    pub fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }

    pub fn genre_string(&self) -> String {
        String::new()
    }

    pub fn albums(&self) -> Vec<VlcMediaLibraryAlbum> {
        vec![self.clone()]
    }

    pub fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Album
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryAlbum {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.relationship_media_items.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub name: String,
    pub number_of_tracks: u32,
    pub favorited: bool,
    pub relationship_artists: Vec<VlcMediaLibraryArtist>,
    pub relationship_albums: Vec<VlcMediaLibraryAlbum>,
    pub relationship_media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryGenre {
    pub fn from_raw(p_genre: Option<&VlcMlGenreT>) -> Self {
        let Some(g) = p_genre else {
            return Self {
                library_id: 0,
                small_artwork_generated: false,
                small_artwork_mrl: None,
                name: String::new(),
                number_of_tracks: 0,
                favorited: false,
                relationship_artists: Vec::new(),
                relationship_albums: Vec::new(),
                relationship_media_items: Vec::new(),
            };
        };
        let small_mrl = g.thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl.clone();
        Self {
            library_id: g.i_id,
            small_artwork_generated: small_mrl.is_some(),
            small_artwork_mrl: small_mrl,
            name: to_ns_str(g.psz_name.as_deref()),
            number_of_tracks: g.i_nb_tracks,
            favorited: g.b_is_favorite,
            relationship_artists: Vec::new(),
            relationship_albums: Vec::new(),
            relationship_media_items: Vec::new(),
        }
    }

    pub fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Genre".to_string()
        } else {
            self.name.clone()
        }
    }

    pub fn duration_string(&self) -> String {
        if self.number_of_tracks == 1 {
            "1 song".to_string()
        } else {
            format!("{} songs", self.number_of_tracks)
        }
    }

    pub fn genres(&self) -> Vec<VlcMediaLibraryGenre> {
        vec![self.clone()]
    }

    pub fn matching_parent_type(&self) -> VlcMediaLibraryParentGroupType {
        VlcMediaLibraryParentGroupType::Genre
    }

    pub fn iterate_media_items_with_block_ordered_by<F>(
        &self,
        mut media_item_block: F,
        media_item_parent_type: VlcMlParentType,
    ) where
        F: FnMut(&VlcMediaLibraryMediaItem),
    {
        self.enumerate_media_items_with_block_ordered_by(
            |item, _| media_item_block(item),
            media_item_parent_type,
        );
    }

    pub fn enumerate_media_items_with_block_ordered_by<F>(
        &self,
        mut media_item_block: F,
        media_item_parent_type: VlcMlParentType,
    ) where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut should_stop = false;
        match media_item_parent_type {
            VlcMlParentType::Artist => {
                for artist in &self.relationship_artists {
                    if should_stop {
                        break;
                    }
                    artist.enumerate_media_items_with_block(|item, stop| {
                        if should_stop {
                            *stop = true;
                            return;
                        }
                        media_item_block(item, stop);
                        if *stop {
                            should_stop = true;
                        }
                    });
                }
            }
            VlcMlParentType::Album => {
                for album in &self.relationship_albums {
                    if should_stop {
                        break;
                    }
                    album.enumerate_media_items_with_block(|item, stop| {
                        if should_stop {
                            *stop = true;
                            return;
                        }
                        media_item_block(item, stop);
                        if *stop {
                            should_stop = true;
                        }
                    });
                }
            }
            _ => {
                for item in &self.relationship_media_items {
                    if should_stop {
                        break;
                    }
                    let mut stop = false;
                    media_item_block(item, &mut stop);
                    if stop {
                        should_stop = true;
                    }
                }
            }
        }
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGenre {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.relationship_media_items.clone()
    }

    fn enumerate_media_items_with_block<F>(&self, media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        self.enumerate_media_items_with_block_ordered_by(
            media_item_block,
            VlcMlParentType::Album,
        );
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryShow {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub name: String,
    pub summary: String,
    pub tvdb_id: String,
    pub release_year: u32,
    pub episode_count: u32,
    pub season_count: u32,
    pub relationship_episodes: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryShow {
    pub fn from_raw(p_show: Option<&VlcMlShowT>) -> Self {
        let Some(s) = p_show else {
            return Self::default();
        };
        let artwork_mrl = to_ns_str(s.psz_artwork_mrl.as_deref());
        Self {
            library_id: s.i_id,
            small_artwork_generated: !artwork_mrl.is_empty(),
            small_artwork_mrl: artwork_mrl,
            name: to_ns_str(s.psz_name.as_deref()),
            summary: to_ns_str(s.psz_summary.as_deref()),
            tvdb_id: to_ns_str(s.psz_tvdb_id.as_deref()),
            release_year: s.i_release_year,
            episode_count: s.i_nb_episodes,
            season_count: s.i_nb_seasons,
            relationship_episodes: Vec::new(),
        }
    }

    pub fn display_string(&self) -> String {
        self.name.clone()
    }

    pub fn primary_detail_string(&self) -> String {
        let season_str = if self.season_count == 1 {
            "1 season".to_string()
        } else {
            format!("{} seasons", self.season_count)
        };
        let episode_str = if self.episode_count == 1 {
            "1 episode".to_string()
        } else {
            format!("{} episodes", self.episode_count)
        };
        format!("{season_str}, {episode_str}")
    }

    pub fn secondary_detail_string(&self) -> String {
        format!("Released in {}", self.release_year)
    }

    pub fn episodes(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.relationship_episodes.clone()
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryShow {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryShow {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.episodes()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryGroup {
    pub library_id: i64,
    pub name: String,
    pub number_of_total_items: usize,
    pub number_of_video_items: usize,
    pub number_of_audio_items: usize,
    pub number_of_unknown_items: usize,
    pub number_of_present_total_items: usize,
    pub number_of_present_video_items: usize,
    pub number_of_present_audio_items: usize,
    pub number_of_present_unknown_items: usize,
    pub number_of_seen_items: usize,
    pub number_of_present_seen_items: usize,
    pub duration: i64,
    pub creation_date_timestamp: i64,
    pub last_modification_date_timestamp: i64,
    pub relationship_media_items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcMediaLibraryGroup {
    pub fn from_raw(p_group: &VlcMlGroupT) -> Self {
        Self {
            library_id: p_group.i_id,
            name: to_ns_str(p_group.psz_name.as_deref()),
            number_of_total_items: p_group.i_nb_total_media,
            number_of_video_items: p_group.i_nb_video,
            number_of_audio_items: p_group.i_nb_audio,
            number_of_unknown_items: p_group.i_nb_unknown,
            number_of_present_total_items: p_group.i_nb_present_media,
            number_of_present_video_items: p_group.i_nb_present_video,
            number_of_present_audio_items: p_group.i_nb_present_audio,
            number_of_present_unknown_items: p_group.i_nb_present_unknown,
            number_of_seen_items: p_group.i_nb_seen,
            number_of_present_seen_items: p_group.i_nb_present_seen,
            duration: p_group.i_duration,
            creation_date_timestamp: p_group.i_creation_date,
            last_modification_date_timestamp: p_group.i_last_modification_date,
            relationship_media_items: Vec::new(),
        }
    }

    pub fn display_string(&self) -> String {
        if self.name.is_empty() {
            "Unknown Group".to_string()
        } else {
            self.name.clone()
        }
    }

    pub fn primary_detail_string(&self) -> String {
        if self.number_of_total_items == 1 {
            "1 item".to_string()
        } else {
            format!("{} items", self.number_of_total_items)
        }
    }

    pub fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryGroup {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.first_media_item() {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryGroup {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        if !self.relationship_media_items.is_empty() {
            return self.relationship_media_items.clone();
        }
        Vec::new()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub display_string: String,
    pub primary_detail_string: String,
    pub duration_string: String,
    pub mrl: String,
    pub number_of_media: u32,
    pub number_of_audios: u32,
    pub number_of_videos: u32,
    pub number_of_unknowns: u32,
    pub number_of_present_media: u32,
    pub number_of_present_audios: u32,
    pub number_of_present_videos: u32,
    pub number_of_present_unknowns: u32,
    pub creation_date_timestamp: i64,
    pub duration: i64,
    pub number_duration_unknown: u32,
    pub read_only: bool,
    pub favorited: bool,
    pub cached_media_items: Option<Vec<VlcMediaLibraryMediaItem>>,
}

impl VlcMediaLibraryPlaylist {
    pub fn from_raw(p_playlist: Option<&VlcMlPlaylistT>) -> Self {
        let Some(p) = p_playlist else {
            return Self::default();
        };
        let primary_detail_string = if p.i_nb_media == 0 {
            "No item".to_string()
        } else if p.i_nb_media == 1 {
            "1 item".to_string()
        } else {
            format!("{} items", p.i_nb_media)
        };
        Self {
            library_id: p.i_id,
            small_artwork_generated: p.psz_artwork_mrl.is_some(),
            small_artwork_mrl: to_ns_str(p.psz_artwork_mrl.as_deref()),
            display_string: to_ns_str(p.psz_name.as_deref()),
            primary_detail_string,
            duration_string: string_with_time_from_milliseconds(p.i_duration),
            mrl: to_ns_str(p.psz_mrl.as_deref()),
            number_of_media: p.i_nb_media,
            number_of_audios: p.i_nb_audio,
            number_of_videos: p.i_nb_video,
            number_of_unknowns: p.i_nb_unknown,
            number_of_present_media: p.i_nb_present_media,
            number_of_present_audios: p.i_nb_present_audio,
            number_of_present_videos: p.i_nb_present_video,
            number_of_present_unknowns: p.i_nb_present_unknown,
            creation_date_timestamp: p.i_creation_date,
            duration: p.i_duration,
            number_duration_unknown: p.i_nb_duration_unknown,
            read_only: p.b_is_read_only,
            favorited: p.b_is_favorite,
            cached_media_items: None,
        }
    }

    pub fn is_file_backed(&self, ctx: &VlcLibraryTestContext) -> bool {
        if self.mrl.is_empty() {
            return false;
        }
        let Some(url) = VlcUrl::from_string(&self.mrl) else {
            return false;
        };
        if !url.is_file_url() {
            return false;
        }
        ctx.file_exists(&url.path())
    }

    pub fn append_media_items(
        &mut self,
        media_items: &[VlcMediaLibraryMediaItem],
        has_media_library: bool,
    ) -> bool {
        if self.read_only || media_items.is_empty() || !has_media_library {
            return false;
        }
        self.cached_media_items = None;
        true
    }

    pub fn rename_to(&mut self, name: &str, has_media_library: bool) -> bool {
        if self.read_only || name.is_empty() || !has_media_library {
            return false;
        }
        self.display_string = name.to_string();
        true
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryPlaylist {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if self.mrl.is_empty() {
            return;
        }
        let Some(url) = VlcUrl::from_string(&self.mrl) else {
            return;
        };
        if !url.is_file_url() {
            return;
        }
        ctx.activate_file_viewer_selecting_urls(&[url]);
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        if !self.mrl.is_empty()
            && let Some(url) = VlcUrl::from_string(&self.mrl)
            && url.is_file_url()
            && ctx.file_exists(&url.path())
            && ctx.trash_item_at_url(&url).is_ok()
        {
            return;
        }
        // Fallback: delete from media library (no-op in pure test harness without live ML)
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.cached_media_items.clone().unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub media_type: VlcMlMediaType,
    pub media_sub_type: VlcMlMediaSubtype,
    pub files: Vec<VlcMediaLibraryFile>,
    pub tracks: Vec<VlcMediaLibraryTrack>,
    pub first_video_track: Option<VlcMediaLibraryTrack>,
    pub year: i32,
    pub duration: i64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub progress: f32,
    pub title: String,
    pub favorited: bool,
    pub is_file_backed: bool,
    pub show_episode: Option<VlcMediaLibraryShowEpisode>,
    pub movie: Option<VlcMediaLibraryMovie>,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
    pub test_input_item: Option<VlcInputItem>,
    pub test_cached_artist_name: Option<String>,
    pub test_genre_for_track: Option<VlcMediaLibraryGenre>,
}

impl VlcMediaLibraryMediaItem {
    pub fn from_raw(p_media_item: Option<&VlcMlMediaT>, has_library: bool) -> Option<Self> {
        let m = p_media_item?;
        if !has_library {
            return None;
        }
        let small_mrl = m.thumbnails[VLC_ML_THUMBNAIL_SMALL].psz_mrl.clone();
        let is_album_track = m.i_subtype == VlcMlMediaSubtype::AlbumTrack;

        let files: Vec<VlcMediaLibraryFile> = m
            .p_files
            .iter()
            .map(|f| VlcMediaLibraryFile::from_raw(Some(f)))
            .collect();

        let mut tracks = Vec::with_capacity(m.p_tracks.len());
        let mut first_video_track = None;
        for raw_track in &m.p_tracks {
            let track = VlcMediaLibraryTrack::from_raw(Some(raw_track));
            if track.track_type == VlcMlTrackType::Video && first_video_track.is_none() {
                first_video_track = Some(track.clone());
            }
            tracks.push(track);
        }

        let movie = if m.i_subtype == VlcMlMediaSubtype::Movie {
            Some(VlcMediaLibraryMovie::from_raw(Some(m)))
        } else {
            None
        };
        let show_episode = if m.i_subtype == VlcMlMediaSubtype::ShowEpisode {
            Some(VlcMediaLibraryShowEpisode::from_raw(Some(&m.show_episode)))
        } else {
            None
        };
        let (artist_id, album_id, genre_id, track_number, disc_number) =
            if m.i_subtype == VlcMlMediaSubtype::AlbumTrack {
                (
                    m.album_track.i_artist_id,
                    m.album_track.i_album_id,
                    m.album_track.i_genre_id,
                    m.album_track.i_track_nb,
                    m.album_track.i_disc_nb,
                )
            } else {
                (0, 0, 0, 0, 0)
            };

        Some(Self {
            library_id: m.i_id,
            small_artwork_generated: small_mrl.is_some(),
            small_artwork_mrl: small_mrl,
            primary_actionable_detail: is_album_track,
            secondary_actionable_detail: is_album_track,
            media_type: m.i_type,
            media_sub_type: m.i_subtype,
            files,
            tracks,
            first_video_track,
            year: m.i_year,
            duration: m.i_duration,
            play_count: m.i_playcount,
            last_played_date: m.i_last_played_date,
            progress: m.f_progress,
            title: to_ns_str(m.psz_title.as_deref()),
            favorited: m.b_is_favorite,
            is_file_backed: true,
            show_episode,
            movie,
            artist_id,
            album_id,
            genre_id,
            track_number,
            disc_number,
            test_input_item: None,
            test_cached_artist_name: None,
            test_genre_for_track: None,
        })
    }

    pub const fn supports_secure_coding() -> bool {
        true
    }

    pub fn readable_media_type(&self) -> &'static str {
        match self.media_type {
            VlcMlMediaType::Audio => "Audio",
            VlcMlMediaType::Video => "Video",
            VlcMlMediaType::Unknown => "Unknown Media Type",
        }
    }

    pub fn readable_media_sub_type(&self) -> &'static str {
        match self.media_sub_type {
            VlcMlMediaSubtype::Movie => "Movie",
            VlcMlMediaSubtype::ShowEpisode => "Show Episode",
            VlcMlMediaSubtype::AlbumTrack => "Album Track",
            VlcMlMediaSubtype::Unknown => "Unknown Media Type",
        }
    }

    pub fn display_string(&self) -> String {
        if self.title.is_empty() {
            "Unknown item".to_string()
        } else {
            self.title.clone()
        }
    }

    pub fn duration_string(&self) -> String {
        string_with_time_from_milliseconds(self.duration)
    }

    fn contextual_primary_detail_string(&self, ctx: &VlcLibraryTestContext) -> Option<String> {
        match self.media_sub_type {
            VlcMlMediaSubtype::ShowEpisode => self
                .test_input_item
                .as_ref()
                .and_then(|ii| ii.show_name())
                .map(str::to_string),
            VlcMlMediaSubtype::Movie => self
                .test_input_item
                .as_ref()
                .and_then(|ii| ii.director())
                .map(str::to_string),
            VlcMlMediaSubtype::AlbumTrack => self
                .test_cached_artist_name
                .clone()
                .or_else(|| ctx.cached_artist_name.clone()),
            VlcMlMediaSubtype::Unknown => None,
        }
    }

    pub fn primary_detail_string(&self, ctx: &VlcLibraryTestContext) -> String {
        if let Some(contextual) = self.contextual_primary_detail_string(ctx)
            && !contextual.is_empty()
        {
            return contextual;
        }
        self.duration_string()
    }

    pub fn secondary_detail_string(&self) -> Option<String> {
        match self.media_sub_type {
            VlcMlMediaSubtype::ShowEpisode => {
                let ep = self.show_episode.as_ref()?;
                Some(format!(
                    "Season {}, Episode {}",
                    ep.season_number, ep.episode_number
                ))
            }
            VlcMlMediaSubtype::AlbumTrack => {
                if let Some(genre) = &self.test_genre_for_track {
                    return Some(genre.name.clone());
                }
                self.test_input_item
                    .as_ref()
                    .and_then(|ii| ii.date())
                    .map(str::to_string)
            }
            _ => self
                .test_input_item
                .as_ref()
                .and_then(|ii| ii.date())
                .map(str::to_string),
        }
    }

    pub fn primary_actionable_detail_library_item(
        &self,
    ) -> Option<VlcMediaLibraryParentGroupType> {
        if self.media_sub_type == VlcMlMediaSubtype::AlbumTrack && self.artist_id > 0 {
            Some(VlcMediaLibraryParentGroupType::Artist)
        } else {
            None
        }
    }

    pub fn secondary_actionable_detail_library_item(
        &self,
    ) -> Option<VlcMediaLibraryParentGroupType> {
        if self.media_sub_type == VlcMlMediaSubtype::AlbumTrack && self.genre_id > 0 {
            Some(VlcMediaLibraryParentGroupType::Genre)
        } else {
            None
        }
    }

    pub fn encode_with_coder(&self) -> Vec<u8> {
        format!(
            "VLCARCHIVE1|MediaItem|{K_VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID_KEY}={}",
            self.library_id
        )
        .into_bytes()
    }

    pub fn decode_int64_from_archive(data: &[u8], key: &str) -> VlcResult<i64> {
        let s = std::str::from_utf8(data)
            .map_err(|_| VlcError::InvalidArg("non-UTF8 archive".to_string()))?;
        let rest = s
            .strip_prefix("VLCARCHIVE1|MediaItem|")
            .ok_or_else(|| VlcError::InvalidArg("invalid archive header".to_string()))?;
        for pair in rest.split(';') {
            if let Some((k, v)) = pair.split_once('=')
                && k == key
            {
                return v
                    .parse::<i64>()
                    .map_err(|_| VlcError::InvalidArg("invalid int64".to_string()));
            }
        }
        Err(VlcError::NotFound(key.to_string()))
    }

    pub fn init_with_coder(
        decoder_data: Option<&[u8]>,
        ctx: &VlcLibraryTestContext,
    ) -> Option<Self> {
        let data = decoder_data?;
        let id = Self::decode_int64_from_archive(data, K_VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID_KEY)
            .ok()?;
        ctx.known_media_items.get(&id).cloned()
    }

    pub fn encode_unexpected_dictionary_archive(pairs: &[(&str, &str)]) -> Vec<u8> {
        let body: Vec<String> = pairs.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("VLCARCHIVE1|Dict|{}", body.join(";")).into_bytes()
    }

    pub fn media_items_from_pasteboard_data(
        data: &[u8],
        ctx: &VlcLibraryTestContext,
    ) -> Option<Vec<Self>> {
        let s = std::str::from_utf8(data).ok()?;
        let rest = s.strip_prefix("VLCARCHIVE1|MediaItemArray|")?;
        if rest.is_empty() {
            return Some(Vec::new());
        }
        let mut items = Vec::new();
        for id_str in rest.split(',') {
            let id = id_str.parse::<i64>().ok()?;
            let item = ctx.known_media_items.get(&id)?.clone();
            items.push(item);
        }
        Some(items)
    }

    pub fn set_favorite(&mut self, favorite: bool) -> i32 {
        self.favorited = favorite;
        VLC_SUCCESS
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first_file) = self.files.first()
            && let Some(url) = first_file.file_url()
        {
            ctx.activate_file_viewer_selecting_urls(&[url]);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        for file_to_trash in &self.files {
            if let Some(url) = file_to_trash.file_url() {
                let _ = ctx.trash_item_at_url(&url);
            }
        }
        ctx.reload_media_library_folders();
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string()
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        Some(self.clone())
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        vec![self.clone()]
    }

    fn enumerate_media_items_with_block<F>(&self, mut media_item_block: F)
    where
        F: FnMut(&VlcMediaLibraryMediaItem, &mut bool),
    {
        let mut stop = false;
        media_item_block(self, &mut stop);
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryEntryPoint {
    pub mrl: Option<String>,
    pub decoded_mrl: Option<String>,
    pub is_present: bool,
    pub is_banned: bool,
}

impl VlcMediaLibraryEntryPoint {
    pub fn from_raw(p_entry_point: Option<&VlcMlFolderT>) -> Self {
        let Some(ep) = p_entry_point else {
            return Self::default();
        };
        let mrl = ep.psz_mrl.as_deref().map(str::to_string);
        let decoded_mrl = ep.psz_mrl.as_deref().map(vlc_uri_decode);
        Self {
            mrl,
            decoded_mrl,
            is_present: ep.b_present,
            is_banned: ep.b_banned,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryDummyItem {
    pub library_id: i64,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: String,
    pub display_string: String,
    pub primary_detail_string: Option<String>,
    pub secondary_detail_string: Option<String>,
    pub duration_string: String,
    pub is_file_backed: bool,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub media_items_list: Option<Vec<VlcMediaLibraryMediaItem>>,
}

impl VlcMediaLibraryDummyItem {
    pub fn new_with_details(
        display_string: &str,
        primary_detail_string: Option<&str>,
        secondary_detail_string: Option<&str>,
    ) -> Self {
        Self {
            library_id: -1,
            small_artwork_generated: false,
            small_artwork_mrl: String::new(),
            display_string: display_string.to_string(),
            primary_detail_string: primary_detail_string.map(str::to_string),
            secondary_detail_string: secondary_detail_string.map(str::to_string),
            duration_string: String::new(),
            is_file_backed: false,
            primary_actionable_detail: false,
            secondary_actionable_detail: false,
            media_items_list: None,
        }
    }

    pub fn new_with_media_items(
        display_string: &str,
        media_items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        let count = media_items.len();
        let detail_string = if count == 1 {
            "1 item".to_string()
        } else {
            format!("{count} items")
        };
        let mut item = Self::new_with_details(display_string, Some(&detail_string), Some(""));
        item.media_items_list = Some(media_items);
        item
    }

    pub fn set_favorite(&mut self, favorite: bool) -> i32 {
        let Some(items) = &mut self.media_items_list else {
            return VLC_EGENERIC;
        };
        if items.is_empty() {
            return VLC_EGENERIC;
        }
        let mut last_result = VLC_SUCCESS;
        for media_item in items.iter_mut() {
            let res = media_item.set_favorite(favorite);
            if res != VLC_SUCCESS {
                last_result = res;
            }
        }
        last_result
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryDummyItem {
    fn reveal_in_finder(&self, ctx: &mut VlcLibraryTestContext) {
        if let Some(first) = self.media_items_list.as_ref().and_then(|v| v.first()) {
            first.reveal_in_finder(ctx);
        }
    }

    fn move_to_trash(&self, ctx: &mut VlcLibraryTestContext) {
        self.iterate_media_items_with_block(|item| item.move_to_trash(ctx));
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryDummyItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> String {
        self.display_string.clone()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.media_items_list.clone().unwrap_or_default()
    }
}

// ============================================================================
// Test Support Fixture Builders (`VLCLibraryDataTypesTestSupport.m`)
// ============================================================================

pub fn test_media_item_with_subtype(subtype: VlcMlMediaSubtype) -> VlcMediaLibraryMediaItem {
    test_media_item_with_type_and_subtype(VlcMlMediaType::Video, subtype)
}

pub fn test_media_item_with_empty_title(subtype: VlcMlMediaSubtype) -> VlcMediaLibraryMediaItem {
    test_media_item_with_type_and_subtype_and_title(VlcMlMediaType::Video, subtype, "", None, None)
}

pub fn test_media_item_with_type_and_subtype(
    media_type: VlcMlMediaType,
    subtype: VlcMlMediaSubtype,
) -> VlcMediaLibraryMediaItem {
    test_media_item_with_type_and_subtype_and_title(media_type, subtype, "Media", None, None)
}

pub fn test_media_item_with_input_metadata(
    subtype: VlcMlMediaSubtype,
    metadata: Option<HashMap<String, String>>,
) -> VlcMediaLibraryMediaItem {
    let input_item = metadata.map(|m| VlcInputItem {
        metadata: m,
        artist_override: None,
    });
    test_media_item_with_type_and_subtype_and_title(
        VlcMlMediaType::Video,
        subtype,
        "Media",
        input_item,
        None,
    )
}

pub fn test_media_item_with_input_metadata_and_file_urls(
    subtype: VlcMlMediaSubtype,
    metadata: Option<HashMap<String, String>>,
    file_urls: Option<Vec<VlcUrl>>,
) -> VlcMediaLibraryMediaItem {
    let input_item = metadata.map(|m| VlcInputItem {
        metadata: m,
        artist_override: None,
    });
    test_media_item_with_type_and_subtype_and_title(
        VlcMlMediaType::Video,
        subtype,
        "Media",
        input_item,
        file_urls,
    )
}

fn test_media_item_with_type_and_subtype_and_title(
    media_type: VlcMlMediaType,
    subtype: VlcMlMediaSubtype,
    title: &str,
    input_item: Option<VlcInputItem>,
    file_urls: Option<Vec<VlcUrl>>,
) -> VlcMediaLibraryMediaItem {
    let resolved_urls = file_urls.unwrap_or_else(|| vec![VlcUrl::file_url_with_path("/tmp/media.mp4")]);
    assert!(
        resolved_urls.len() <= 2,
        "Test fixture supports at most two files"
    );

    let p_files: Vec<VlcMlFileT> = resolved_urls
        .iter()
        .enumerate()
        .map(|(idx, url)| VlcMlFileT {
            psz_mrl: Some(url.absolute_string().to_string()),
            i_type: if idx == 0 {
                VlcMlFileType::Main
            } else {
                VlcMlFileType::Unknown
            },
            ..VlcMlFileT::default()
        })
        .collect();

    let p_tracks = vec![
        VlcMlMediaTrackT {
            psz_codec: Some("avc1".to_string()),
            i_type: VlcMlTrackType::Video,
            v: VlcMlMediaTrackVideoT {
                i_width: 1920,
                i_height: 1080,
                i_sar_num: 16,
                i_sar_den: 9,
                i_fps_num: 24,
                i_fps_den: 1,
            },
            ..VlcMlMediaTrackT::default()
        },
        VlcMlMediaTrackT {
            psz_codec: Some("mp4a".to_string()),
            i_type: VlcMlTrackType::Audio,
            ..VlcMlMediaTrackT::default()
        },
    ];

    let mut media = VlcMlMediaT {
        i_id: 13,
        i_type: media_type,
        i_subtype: subtype,
        p_files,
        p_tracks,
        i_year: 2024,
        i_duration: 123_000,
        i_playcount: 2,
        f_progress: 0.5,
        i_last_played_date: 4567,
        psz_title: Some(title.to_string()),
        b_is_favorite: true,
        thumbnails: [
            VlcMlThumbnailT {
                psz_mrl: Some("file:///tmp/media.jpg".to_string()),
            },
            VlcMlThumbnailT::default(),
        ],
        ..VlcMlMediaT::default()
    };

    match subtype {
        VlcMlMediaSubtype::ShowEpisode => {
            media.show_episode.i_episode_nb = 4;
            media.show_episode.i_season_number = 2;
        }
        VlcMlMediaSubtype::Movie => {
            media.movie.psz_summary = Some("Movie summary".to_string());
            media.movie.psz_imdb_id = Some("tt123".to_string());
        }
        VlcMlMediaSubtype::AlbumTrack => {
            media.album_track.i_artist_id = 7;
            media.album_track.i_album_id = 8;
            media.album_track.i_genre_id = 9;
            media.album_track.i_track_nb = 3;
            media.album_track.i_disc_nb = 1;
        }
        VlcMlMediaSubtype::Unknown => {}
    }

    let mut item = VlcMediaLibraryMediaItem::from_raw(Some(&media), true)
        .expect("fixture media item construction must succeed");
    item.test_input_item = input_item;
    item
}

// ============================================================================
// Pure-Rust Port of `VLCLibraryDataTypesTest` (`XCTestCase`)
// ============================================================================

#[derive(Debug, Default)]
pub struct VlcLibraryDataTypesTest;

impl VlcLibraryDataTypesTest {
    pub const fn new() -> Self {
        Self
    }

    pub fn relationship_media_item_with_id(&self, library_id: i64) -> VlcMediaLibraryMediaItem {
        let mut item = test_media_item_with_subtype(VlcMlMediaSubtype::Unknown);
        item.library_id = library_id;
        item.favorited = false;
        item
    }

    pub fn artist_with_multiple_albums(&self) -> VlcMediaLibraryArtist {
        let first = self.relationship_media_item_with_id(1);
        let second = self.relationship_media_item_with_id(2);
        let third = self.relationship_media_item_with_id(3);

        let mut first_album = VlcMediaLibraryAlbum::from_raw(None);
        first_album.relationship_media_items = vec![first, second];
        let mut second_album = VlcMediaLibraryAlbum::from_raw(None);
        second_album.relationship_media_items = vec![third];

        let mut artist = VlcMediaLibraryArtist::from_raw(None);
        artist.relationship_albums = vec![first_album, second_album];
        artist
    }

    pub fn genre_with_multiple_parent_relationships(&self) -> VlcMediaLibraryGenre {
        let first = self.relationship_media_item_with_id(1);
        let second = self.relationship_media_item_with_id(2);
        let third = self.relationship_media_item_with_id(3);

        let mut first_album = VlcMediaLibraryAlbum::from_raw(None);
        first_album.relationship_media_items = vec![first.clone(), second.clone()];
        let mut second_album = VlcMediaLibraryAlbum::from_raw(None);
        second_album.relationship_media_items = vec![third.clone()];

        let mut first_artist = VlcMediaLibraryArtist::from_raw(None);
        first_artist.relationship_albums = vec![first_album.clone()];
        let mut second_artist = VlcMediaLibraryArtist::from_raw(None);
        second_artist.relationship_albums = vec![second_album.clone()];

        let mut genre = VlcMediaLibraryGenre::from_raw(None);
        genre.relationship_media_items = vec![first, third, second];
        genre.relationship_albums = vec![first_album, second_album];
        genre.relationship_artists = vec![first_artist, second_artist];
        genre
    }

    pub fn test_file_maps_fields(&self) {
        let file = VlcMlFileT {
            psz_mrl: Some("file:///tmp/VLC%20Test.mp4".to_string()),
            i_last_modification_date: 1234,
            i_type: VlcMlFileType::Subtitle,
            b_external: true,
            b_removable: true,
            b_present: true,
        };
        let library_file = VlcMediaLibraryFile::from_raw(Some(&file));
        assert_eq!(library_file.mrl, "file:///tmp/VLC%20Test.mp4");
        assert_eq!(
            library_file.file_url(),
            VlcUrl::from_string("file:///tmp/VLC%20Test.mp4")
        );
        assert_eq!(library_file.file_type, VlcMlFileType::Subtitle);
        assert!(library_file.external);
        assert!(library_file.removable);
        assert!(library_file.present);
        assert_eq!(library_file.last_modification_date, 1234);
    }

    pub fn test_file_readable_types(&self) {
        let cases = [
            (VlcMlFileType::Main, "Main"),
            (VlcMlFileType::Part, "Part"),
            (VlcMlFileType::Playlist, "Playlist"),
            (VlcMlFileType::Soundtrack, "Soundtrack"),
            (VlcMlFileType::Subtitle, "Subtitle"),
            (VlcMlFileType::Unknown, "Unknown"),
        ];
        for (file_type, expected) in cases {
            let file = VlcMlFileT {
                i_type: file_type,
                ..VlcMlFileT::default()
            };
            let typed_file = VlcMediaLibraryFile::from_raw(Some(&file));
            assert_eq!(typed_file.readable_file_type(), expected);
        }
    }

    pub fn test_track_maps_fields(&self) {
        let track = VlcMlMediaTrackT {
            psz_codec: Some("mp4a".to_string()),
            psz_language: Some("en".to_string()),
            psz_description: Some("Main audio".to_string()),
            i_type: VlcMlTrackType::Audio,
            i_bitrate: 192_000,
            a: VlcMlMediaTrackAudioT {
                i_nb_channels: 2,
                i_sample_rate: 48_000,
            },
            ..VlcMlMediaTrackT::default()
        };
        let audio_track = VlcMediaLibraryTrack::from_raw(Some(&track));
        assert_eq!(audio_track.codec, "mp4a");
        assert_eq!(audio_track.language, "en");
        assert_eq!(audio_track.track_description, "Main audio");
        assert_eq!(audio_track.track_type, VlcMlTrackType::Audio);
        assert_eq!(audio_track.bitrate, 192_000);
        assert_eq!(audio_track.number_of_audio_channels, 2);
        assert_eq!(audio_track.audio_sample_rate, 48_000);
    }

    pub fn test_track_readable_types(&self) {
        let cases = [
            (VlcMlTrackType::Audio, "Audio"),
            (VlcMlTrackType::Video, "Video"),
            (VlcMlTrackType::Unknown, "Unknown"),
        ];
        for (track_type, expected) in cases {
            let track = VlcMlMediaTrackT {
                i_type: track_type,
                ..VlcMlMediaTrackT::default()
            };
            let typed_track = VlcMediaLibraryTrack::from_raw(Some(&track));
            assert_eq!(typed_track.readable_track_type(), expected);
        }
    }

    pub fn test_track_readable_codec_names(&self) {
        let codecs = [
            ("avc1", "H264 - MPEG-4 AVC (part 10)"),
            ("mp4a", "MPEG AAC Audio"),
        ];
        for (codec, readable_name) in codecs {
            let track = VlcMlMediaTrackT {
                psz_codec: Some(codec.to_string()),
                ..VlcMlMediaTrackT::default()
            };
            let typed_track = VlcMediaLibraryTrack::from_raw(Some(&track));
            assert_eq!(typed_track.readable_codec_name(), readable_name);
        }
    }

    pub fn test_audio_track_has_no_resolution_label(&self) {
        let track = VlcMlMediaTrackT {
            i_type: VlcMlTrackType::Audio,
            v: VlcMlMediaTrackVideoT {
                i_width: 1920,
                i_height: 1080,
                ..VlcMlMediaTrackVideoT::default()
            },
            ..VlcMlMediaTrackT::default()
        };
        let audio_track = VlcMediaLibraryTrack::from_raw(Some(&track));
        assert_eq!(audio_track.resolution_label, None);
    }

    pub fn test_track_resolution_labels(&self) {
        let resolutions = [
            (640, 360, None),
            (960, 540, Some("SD")),
            (1920, 1080, Some("HD")),
            (3840, 2160, Some("4K")),
            (7680, 4320, Some("8K")),
        ];
        for (width, height, expected) in resolutions {
            let track = VlcMlMediaTrackT {
                i_type: VlcMlTrackType::Video,
                v: VlcMlMediaTrackVideoT {
                    i_width: width,
                    i_height: height,
                    ..VlcMlMediaTrackVideoT::default()
                },
                ..VlcMlMediaTrackT::default()
            };
            let video_track = VlcMediaLibraryTrack::from_raw(Some(&track));
            assert_eq!(video_track.resolution_label.as_deref(), expected);
        }
    }

    pub fn test_video_track_maps_video_fields(&self) {
        let track = VlcMlMediaTrackT {
            i_type: VlcMlTrackType::Video,
            v: VlcMlMediaTrackVideoT {
                i_width: 1920,
                i_height: 1080,
                i_sar_num: 16,
                i_sar_den: 9,
                i_fps_num: 24,
                i_fps_den: 1,
            },
            ..VlcMlMediaTrackT::default()
        };
        let video_track = VlcMediaLibraryTrack::from_raw(Some(&track));
        assert_eq!(video_track.video_width, 1920);
        assert_eq!(video_track.video_height, 1080);
        assert_eq!(video_track.source_aspect_ratio, 16);
        assert_eq!(video_track.source_aspect_ratio_denominator, 9);
        assert_eq!(video_track.frame_rate, 24);
        assert_eq!(video_track.frame_rate_denominator, 1);
    }

    pub fn test_show_episode_maps_fields(&self) {
        let episode = VlcMlShowEpisodeT {
            psz_summary: Some("Episode summary".to_string()),
            psz_tvdb_id: Some("tvdb-123".to_string()),
            i_episode_nb: 3,
            i_season_number: 2,
        };
        let show_episode = VlcMediaLibraryShowEpisode::from_raw(Some(&episode));
        assert_eq!(show_episode.summary, "Episode summary");
        assert_eq!(show_episode.tvdb_id, "tvdb-123");
        assert_eq!(show_episode.episode_number, 3);
        assert_eq!(show_episode.season_number, 2);
    }

    pub fn test_artist_properties_and_defaults(&self) {
        let mut artist_data = VlcMlArtistT {
            i_id: 7,
            psz_name: Some("Artist".to_string()),
            psz_shortbio: Some("Biography".to_string()),
            psz_mb_id: Some("mb-artist".to_string()),
            i_nb_album: 2,
            i_nb_tracks: 3,
            i_nb_present_tracks: 2,
            b_is_favorite: true,
            thumbnails: [
                VlcMlThumbnailT {
                    psz_mrl: Some("file:///tmp/artist.jpg".to_string()),
                },
                VlcMlThumbnailT::default(),
            ],
        };
        let artist = VlcMediaLibraryArtist::from_raw(Some(&artist_data));
        assert_eq!(artist.library_id, 7);
        assert_eq!(artist.name, "Artist");
        assert_eq!(artist.display_string(), "Artist");
        assert_eq!(artist.short_biography, "Biography");
        assert_eq!(artist.music_brainz_id, "mb-artist");
        assert_eq!(artist.number_of_albums, 2);
        assert_eq!(artist.number_of_present_tracks, 2);
        assert_eq!(artist.duration_string(), "2 albums, 3 songs");
        assert!(artist.favorited);
        assert!(artist.small_artwork_generated);
        assert_eq!(
            artist.small_artwork_mrl.as_deref(),
            Some("file:///tmp/artist.jpg")
        );
        assert_eq!(
            artist.matching_parent_type(),
            VlcMediaLibraryParentGroupType::Artist
        );

        artist_data.i_nb_album = 1;
        artist_data.i_nb_tracks = 1;
        let singular_artist = VlcMediaLibraryArtist::from_raw(Some(&artist_data));
        assert_eq!(singular_artist.duration_string(), "1 album, 1 song");

        let unknown_artist = VlcMediaLibraryArtist::from_raw(Some(&VlcMlArtistT {
            psz_name: Some(String::new()),
            ..VlcMlArtistT::default()
        }));
        assert_eq!(unknown_artist.display_string(), "Unknown Artist");

        let empty_artist = VlcMediaLibraryArtist::from_raw(Some(&VlcMlArtistT::default()));
        assert_eq!(empty_artist.display_string(), "Unknown Artist");
        assert_eq!(empty_artist.duration_string(), "0 albums, 0 songs");
        assert_eq!(empty_artist.genre_string(), "");
    }

    pub fn test_album_and_genre_properties_and_defaults(&self) {
        let empty_album = VlcMediaLibraryAlbum::from_raw(Some(&VlcMlAlbumT::default()));
        assert_eq!(empty_album.display_string(), "Unknown Album");
        assert_eq!(empty_album.duration_string(), "--:--");
        assert_eq!(empty_album.genre_string(), "");

        let empty_genre = VlcMediaLibraryGenre::from_raw(Some(&VlcMlGenreT::default()));
        assert_eq!(empty_genre.display_string(), "Unknown Genre");
        assert_eq!(empty_genre.duration_string(), "0 songs");

        let singular_genre = VlcMediaLibraryGenre::from_raw(Some(&VlcMlGenreT {
            i_nb_tracks: 1,
            ..VlcMlGenreT::default()
        }));
        assert_eq!(singular_genre.duration_string(), "1 song");

        let album_data = VlcMlAlbumT {
            i_id: 8,
            psz_title: Some("Album".to_string()),
            psz_summary: Some("Album summary".to_string()),
            psz_artist: Some("Artist".to_string()),
            i_artist_id: 7,
            i_nb_tracks: 10,
            i_nb_present_tracks: 8,
            i_duration: 61_000,
            i_year: 2026,
            b_is_favorite: true,
            thumbnails: [
                VlcMlThumbnailT {
                    psz_mrl: Some("file:///tmp/album.jpg".to_string()),
                },
                VlcMlThumbnailT::default(),
            ],
        };
        let album = VlcMediaLibraryAlbum::from_raw(Some(&album_data));
        assert_eq!(album.library_id, 8);
        assert_eq!(album.title, "Album");
        assert_eq!(album.display_string(), "Album");
        assert_eq!(album.summary, "Album summary");
        assert_eq!(album.artist_name, "Artist");
        assert_eq!(album.artist_id, 7);
        assert_eq!(album.number_of_tracks, 10);
        assert_eq!(album.number_of_present_tracks, 8);
        assert_eq!(album.duration, 61_000);
        assert_eq!(album.year, 2026);
        assert_eq!(album.duration_string(), "01:01");
        assert_eq!(album.albums(), vec![album.clone()]);
        assert!(album.favorited);
        assert!(album.small_artwork_generated);
        assert_eq!(
            album.small_artwork_mrl.as_deref(),
            Some("file:///tmp/album.jpg")
        );
        assert_eq!(
            album.matching_parent_type(),
            VlcMediaLibraryParentGroupType::Album
        );
        assert_eq!(album.genre_string(), "");

        let genre_data = VlcMlGenreT {
            i_id: 9,
            psz_name: Some("Genre".to_string()),
            i_nb_tracks: 4,
            b_is_favorite: true,
            thumbnails: [
                VlcMlThumbnailT {
                    psz_mrl: Some("file:///tmp/genre.jpg".to_string()),
                },
                VlcMlThumbnailT::default(),
            ],
        };
        let genre = VlcMediaLibraryGenre::from_raw(Some(&genre_data));
        assert_eq!(genre.library_id, 9);
        assert_eq!(genre.name, "Genre");
        assert_eq!(genre.display_string(), "Genre");
        assert_eq!(genre.duration_string(), "4 songs");
        assert!(genre.favorited);
        assert_eq!(genre.genres(), vec![genre.clone()]);
        assert_eq!(
            genre.matching_parent_type(),
            VlcMediaLibraryParentGroupType::Genre
        );
        assert!(genre.small_artwork_generated);
        assert_eq!(
            genre.small_artwork_mrl.as_deref(),
            Some("file:///tmp/genre.jpg")
        );
    }

    pub fn test_artist_and_genre_enumeration(&self) {
        let artist = self.artist_with_multiple_albums();
        let mut enumerated = Vec::new();
        artist.enumerate_media_items_with_block(|item, _| {
            enumerated.push(item.library_id);
        });
        assert_eq!(enumerated, vec![1, 2, 3]);

        let mut stopped_count = 0usize;
        artist.enumerate_media_items_with_block(|_, stop| {
            stopped_count += 1;
            *stop = true;
        });
        assert_eq!(stopped_count, 1);

        let genre = self.genre_with_multiple_parent_relationships();
        let mut default_enum = Vec::new();
        genre.enumerate_media_items_with_block(|item, _| {
            default_enum.push(item.library_id);
        });
        assert_eq!(default_enum, vec![1, 2, 3]);

        let mut album_iter = Vec::new();
        genre.iterate_media_items_with_block_ordered_by(
            |item| album_iter.push(item.library_id),
            VlcMlParentType::Album,
        );
        assert_eq!(album_iter, vec![1, 2, 3]);

        let mut artist_iter = Vec::new();
        genre.iterate_media_items_with_block_ordered_by(
            |item| artist_iter.push(item.library_id),
            VlcMlParentType::Artist,
        );
        assert_eq!(artist_iter, vec![1, 2, 3]);

        let mut nested_stopped_count = 0usize;
        genre.enumerate_media_items_with_block_ordered_by(
            |_, stop| {
                nested_stopped_count += 1;
                *stop = true;
            },
            VlcMlParentType::Album,
        );
        assert_eq!(nested_stopped_count, 1);
    }

    pub fn test_show_group_and_playlist_properties(&self) {
        let mut show_fav_1 = test_media_item_with_subtype(VlcMlMediaSubtype::ShowEpisode);
        show_fav_1.favorited = true;
        let mut show_fav_2 = test_media_item_with_subtype(VlcMlMediaSubtype::ShowEpisode);
        show_fav_2.favorited = true;
        let mut show = VlcMediaLibraryShow::from_raw(None);
        show.relationship_episodes = vec![show_fav_1.clone(), show_fav_2];
        assert!(show.favorited());

        let mut show_unfav = test_media_item_with_subtype(VlcMlMediaSubtype::ShowEpisode);
        show_unfav.favorited = false;
        show.relationship_episodes = vec![show_fav_1.clone(), show_unfav.clone()];
        assert!(!show.favorited());

        let mut group = VlcMediaLibraryGroup::from_raw(&VlcMlGroupT::default());
        group.relationship_media_items = vec![
            show_fav_1.clone(),
            {
                let mut m = show_fav_1.clone();
                m.favorited = true;
                m
            },
        ];
        assert!(group.favorited());
        group.relationship_media_items = vec![show_fav_1, show_unfav];
        assert!(!group.favorited());

        let show_data = VlcMlShowT {
            i_id: 10,
            psz_name: Some("Show".to_string()),
            psz_summary: Some("Show summary".to_string()),
            psz_artwork_mrl: Some("file:///tmp/show.jpg".to_string()),
            psz_tvdb_id: Some("tvdb-show".to_string()),
            i_release_year: 2025,
            i_nb_episodes: 12,
            i_nb_seasons: 3,
        };
        let show_props = VlcMediaLibraryShow::from_raw(Some(&show_data));
        assert_eq!(show_props.library_id, 10);
        assert_eq!(show_props.name, "Show");
        assert_eq!(show_props.display_string(), "Show");
        assert_eq!(show_props.summary, "Show summary");
        assert_eq!(show_props.tvdb_id, "tvdb-show");
        assert_eq!(show_props.release_year, 2025);
        assert_eq!(show_props.episode_count, 12);
        assert_eq!(show_props.season_count, 3);
        assert_eq!(show_props.primary_detail_string(), "3 seasons, 12 episodes");
        assert_eq!(show_props.secondary_detail_string(), "Released in 2025");
        assert!(show_props.small_artwork_generated);
        assert_eq!(show_props.small_artwork_mrl, "file:///tmp/show.jpg");

        let singular_show = VlcMediaLibraryShow::from_raw(Some(&VlcMlShowT {
            i_nb_seasons: 1,
            i_nb_episodes: 1,
            ..VlcMlShowT::default()
        }));
        assert_eq!(
            singular_show.primary_detail_string(),
            "1 season, 1 episode"
        );

        let empty_show = VlcMediaLibraryShow::from_raw(Some(&VlcMlShowT::default()));
        assert_eq!(empty_show.name, "");
        assert_eq!(empty_show.summary, "");
        assert_eq!(empty_show.tvdb_id, "");
        assert_eq!(
            empty_show.primary_detail_string(),
            "0 seasons, 0 episodes"
        );
        assert_eq!(empty_show.secondary_detail_string(), "Released in 0");

        let group_data = VlcMlGroupT {
            i_id: 11,
            psz_name: Some("Group".to_string()),
            i_nb_total_media: 4,
            i_nb_video: 2,
            i_nb_audio: 1,
            i_nb_unknown: 1,
            i_nb_present_media: 3,
            i_nb_present_video: 2,
            i_nb_present_audio: 1,
            i_nb_present_unknown: 0,
            i_nb_seen: 2,
            i_nb_present_seen: 1,
            i_duration: 120_000,
            i_creation_date: 100,
            i_last_modification_date: 200,
        };
        let group_props = VlcMediaLibraryGroup::from_raw(&group_data);
        assert_eq!(group_props.library_id, 11);
        assert_eq!(group_props.name, "Group");
        assert_eq!(group_props.number_of_total_items, 4);
        assert_eq!(group_props.number_of_video_items, 2);
        assert_eq!(group_props.number_of_audio_items, 1);
        assert_eq!(group_props.number_of_unknown_items, 1);
        assert_eq!(group_props.number_of_present_total_items, 3);
        assert_eq!(group_props.number_of_seen_items, 2);
        assert_eq!(group_props.duration, 120_000);
        assert_eq!(group_props.duration_string(), "02:00");
        assert_eq!(group_props.creation_date_timestamp, 100);
        assert_eq!(group_props.last_modification_date_timestamp, 200);

        let singular_group = VlcMediaLibraryGroup::from_raw(&VlcMlGroupT {
            i_nb_total_media: 1,
            ..VlcMlGroupT::default()
        });
        assert_eq!(singular_group.primary_detail_string(), "1 item");

        let present_group = VlcMediaLibraryGroup::from_raw(&VlcMlGroupT {
            psz_name: Some(String::new()),
            i_nb_present_media: 2,
            i_nb_present_video: 1,
            i_nb_present_audio: 1,
            i_nb_present_unknown: 0,
            i_nb_present_seen: 1,
            ..VlcMlGroupT::default()
        });
        assert_eq!(present_group.number_of_present_total_items, 2);
        assert_eq!(present_group.number_of_present_video_items, 1);
        assert_eq!(present_group.number_of_present_audio_items, 1);
        assert_eq!(present_group.number_of_present_unknown_items, 0);
        assert_eq!(present_group.number_of_present_seen_items, 1);
        assert_eq!(present_group.display_string(), "Unknown Group");
        assert!(present_group.media_items().is_empty());
        assert_eq!(present_group.first_media_item(), None);

        let playlist_data = VlcMlPlaylistT {
            i_id: 12,
            psz_name: Some("Playlist".to_string()),
            psz_mrl: Some("file:///tmp/playlist.m3u".to_string()),
            psz_artwork_mrl: Some("file:///tmp/playlist.jpg".to_string()),
            i_nb_media: 2,
            i_nb_audio: 1,
            i_nb_video: 1,
            i_duration: 90_000,
            i_nb_duration_unknown: 1,
            i_creation_date: 300,
            b_is_read_only: true,
            b_is_favorite: true,
            ..VlcMlPlaylistT::default()
        };
        let playlist = VlcMediaLibraryPlaylist::from_raw(Some(&playlist_data));
        assert_eq!(playlist.library_id, 12);
        assert_eq!(playlist.mrl, "file:///tmp/playlist.m3u");
        assert_eq!(playlist.display_string, "Playlist");
        assert!(playlist.small_artwork_generated);
        assert_eq!(playlist.small_artwork_mrl, "file:///tmp/playlist.jpg");
        assert_eq!(playlist.primary_detail_string, "2 items");
        assert_eq!(playlist.duration_string, "01:30");
        assert_eq!(playlist.number_of_media, 2);
        assert_eq!(playlist.number_of_audios, 1);
        assert_eq!(playlist.number_of_videos, 1);
        assert_eq!(playlist.duration, 90_000);
        assert_eq!(playlist.number_duration_unknown, 1);
        assert_eq!(playlist.creation_date_timestamp, 300);
        assert!(playlist.read_only);
        assert!(playlist.favorited);

        let singular_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            i_nb_media: 1,
            ..VlcMlPlaylistT::default()
        }));
        assert_eq!(singular_playlist.primary_detail_string, "1 item");

        let present_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            i_nb_present_media: 3,
            i_nb_present_audio: 1,
            i_nb_present_video: 2,
            i_nb_present_unknown: 0,
            ..VlcMlPlaylistT::default()
        }));
        assert_eq!(present_playlist.number_of_present_media, 3);
        assert_eq!(present_playlist.number_of_present_audios, 1);
        assert_eq!(present_playlist.number_of_present_videos, 2);
        assert_eq!(present_playlist.number_of_present_unknowns, 0);

        let empty_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT::default()));
        assert_eq!(empty_playlist.primary_detail_string, "No item");
        assert_eq!(empty_playlist.duration_string, "--:--");
        assert!(!empty_playlist.read_only);
        assert!(!empty_playlist.favorited);

        let entry_point = VlcMediaLibraryEntryPoint::from_raw(Some(&VlcMlFolderT {
            psz_mrl: Some("file:///tmp/VLC%20Folder".to_string()),
            b_present: true,
            b_banned: true,
        }));
        assert_eq!(
            entry_point.mrl.as_deref(),
            Some("file:///tmp/VLC%20Folder")
        );
        assert_eq!(
            entry_point.decoded_mrl.as_deref(),
            Some("file:///tmp/VLC Folder")
        );
        assert!(entry_point.is_present);
        assert!(entry_point.is_banned);

        let empty_ep = VlcMediaLibraryEntryPoint::from_raw(None);
        assert_eq!(empty_ep.mrl, None);
        assert_eq!(empty_ep.decoded_mrl, None);
        assert!(!empty_ep.is_present);
        assert!(!empty_ep.is_banned);
    }

    pub fn test_file_backed_reveal_trash_and_playlist_mutations(&self) {
        let mut ctx = VlcLibraryTestContext::new();

        let remote_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            psz_mrl: Some("https://example.com/playlist.m3u".to_string()),
            ..VlcMlPlaylistT::default()
        }));
        assert!(!remote_playlist.is_file_backed(&ctx));

        let path = "/tmp/vlc-datatypes-file-backed-test.m3u";
        assert!(ctx.create_file(path));
        let file_mrl = VlcUrl::file_url_with_path(path)
            .absolute_string()
            .to_string();
        let file_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            psz_mrl: Some(file_mrl.clone()),
            ..VlcMlPlaylistT::default()
        }));
        assert!(file_playlist.is_file_backed(&ctx));
        ctx.remove_file(path);
        assert!(!file_playlist.is_file_backed(&ctx));

        // Reveal in Finder (Playlist, MediaItem, DummyItem)
        ctx.reset_appkit_state();
        let reveal_path = "/tmp/vlc-datatypes-reveal-test.m3u";
        assert!(ctx.create_file(reveal_path));
        let reveal_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            psz_mrl: Some(
                VlcUrl::file_url_with_path(reveal_path)
                    .absolute_string()
                    .to_string(),
            ),
            ..VlcMlPlaylistT::default()
        }));
        reveal_playlist.reveal_in_finder(&mut ctx);
        assert_eq!(ctx.revealed_urls.len(), 1);
        ctx.remove_file(reveal_path);

        ctx.reset_appkit_state();
        let no_mrl_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT::default()));
        no_mrl_playlist.reveal_in_finder(&mut ctx);
        assert!(ctx.revealed_urls.is_empty());

        ctx.reset_appkit_state();
        let malformed_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            psz_mrl: Some("http://[invalid".to_string()),
            ..VlcMlPlaylistT::default()
        }));
        malformed_playlist.reveal_in_finder(&mut ctx);
        assert!(ctx.revealed_urls.is_empty());

        ctx.reset_appkit_state();
        let first_url = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-reveal-first-file.mp4");
        let second_url = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-reveal-second-file.mp4");
        let two_file_item = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![first_url.clone(), second_url]),
        );
        two_file_item.reveal_in_finder(&mut ctx);
        assert_eq!(ctx.revealed_urls, vec![first_url]);

        ctx.reset_appkit_state();
        let no_file_item = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![]),
        );
        no_file_item.reveal_in_finder(&mut ctx);
        assert!(ctx.revealed_urls.is_empty());

        ctx.reset_appkit_state();
        let child_url = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-dummy-reveal-file.mp4");
        let child = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![child_url.clone()]),
        );
        let dummy_with_child =
            VlcMediaLibraryDummyItem::new_with_media_items("Collection", vec![child]);
        dummy_with_child.reveal_in_finder(&mut ctx);
        assert_eq!(ctx.revealed_urls, vec![child_url]);

        ctx.reset_appkit_state();
        let empty_dummy = VlcMediaLibraryDummyItem::new_with_media_items("Collection", vec![]);
        empty_dummy.reveal_in_finder(&mut ctx);
        assert!(ctx.revealed_urls.is_empty());

        // Move playlist to trash
        ctx.reset_trash_state();
        let trash_pl_path = "/tmp/vlc-datatypes-move-playlist-to-trash.m3u";
        assert!(ctx.create_file(trash_pl_path));
        let trash_pl = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            psz_mrl: Some(
                VlcUrl::file_url_with_path(trash_pl_path)
                    .absolute_string()
                    .to_string(),
            ),
            ..VlcMlPlaylistT::default()
        }));
        trash_pl.move_to_trash(&mut ctx);
        assert_eq!(ctx.trashed_source_urls.len(), 1);
        assert!(!ctx.file_exists(trash_pl_path));
        assert_eq!(ctx.trash_destination_urls.len(), 1);
        assert!(ctx.file_exists(&ctx.trash_destination_urls[0].path()));
        ctx.reset_trash_state();
        ctx.remove_file(trash_pl_path);

        // Read-only / empty validation on playlist mutations
        let mut ro_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT {
            b_is_read_only: true,
            ..VlcMlPlaylistT::default()
        }));
        let movie = test_media_item_with_subtype(VlcMlMediaSubtype::Movie);
        assert!(!ro_playlist.append_media_items(&[movie], true));
        assert!(!ro_playlist.rename_to("Renamed playlist", true));

        let mut rw_playlist = VlcMediaLibraryPlaylist::from_raw(Some(&VlcMlPlaylistT::default()));
        assert!(!rw_playlist.append_media_items(&[], true));
        assert!(!rw_playlist.rename_to("", true));

        // Trash failure & partial failure tests
        ctx.reset_appkit_state();
        ctx.reset_trash_state();
        ctx.set_trash_failure(true);
        let fail_item = test_media_item_with_input_metadata(VlcMlMediaSubtype::Movie, None);
        let fail_url = fail_item.files[0].file_url().unwrap();
        assert!(ctx.create_file(&fail_url.path()));
        fail_item.move_to_trash(&mut ctx);
        assert_eq!(ctx.trashed_source_urls, vec![fail_url.clone()]);
        assert!(ctx.file_exists(&fail_url.path()));
        assert_eq!(ctx.trash_destination_urls.len(), 0);
        assert!(ctx.did_reload);
        ctx.reset_trash_state();
        ctx.remove_file(&fail_url.path());

        ctx.reset_appkit_state();
        ctx.reset_trash_state();
        let p1 = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-partial-first-file.mp4");
        let p2 = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-partial-second-file.mp4");
        assert!(ctx.create_file(&p1.path()));
        assert!(ctx.create_file(&p2.path()));
        let partial_item = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![p1.clone(), p2.clone()]),
        );
        ctx.set_trash_failure_on_call(2);
        partial_item.move_to_trash(&mut ctx);
        assert_eq!(ctx.trashed_source_urls, vec![p1.clone(), p2.clone()]);
        assert!(!ctx.file_exists(&p1.path()));
        assert!(ctx.file_exists(&p2.path()));
        assert_eq!(ctx.trash_destination_urls.len(), 1);
        assert!(ctx.did_reload);
        ctx.reset_trash_state();
        ctx.remove_file(&p1.path());
        ctx.remove_file(&p2.path());

        // Dummy item multi-child trash
        ctx.reset_appkit_state();
        ctx.reset_trash_state();
        let c1 = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-first-child-file.mp4");
        let c2 = VlcUrl::file_url_with_path("/tmp/vlc-datatypes-second-child-file.mp4");
        assert!(ctx.create_file(&c1.path()));
        assert!(ctx.create_file(&c2.path()));
        let child1 = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![c1.clone()]),
        );
        let child2 = test_media_item_with_input_metadata_and_file_urls(
            VlcMlMediaSubtype::Movie,
            None,
            Some(vec![c2.clone()]),
        );
        let multi_dummy =
            VlcMediaLibraryDummyItem::new_with_media_items("Collection", vec![child1, child2]);
        multi_dummy.move_to_trash(&mut ctx);
        let trashed_set: HashSet<String> = ctx
            .trashed_source_urls
            .iter()
            .map(|u| u.path())
            .collect();
        assert_eq!(
            trashed_set,
            HashSet::from([c1.path(), c2.path()])
        );
        assert!(!ctx.file_exists(&c1.path()));
        assert!(!ctx.file_exists(&c2.path()));
        assert_eq!(ctx.trash_destination_urls.len(), 2);
        assert!(ctx.did_reload);
        ctx.reset_trash_state();
        ctx.remove_file(&c1.path());
        ctx.remove_file(&c2.path());
    }

    pub fn test_media_item_details_subtypes_coding_and_dummy_items(&self) {
        let mut ctx = VlcLibraryTestContext::new();

        let movie = test_media_item_with_subtype(VlcMlMediaSubtype::Movie);
        assert_eq!(movie.library_id, 13);
        assert_eq!(movie.media_type, VlcMlMediaType::Video);
        assert_eq!(movie.readable_media_type(), "Video");
        assert_eq!(movie.title, "Media");
        assert_eq!(movie.display_string(), "Media");
        assert_eq!(movie.year, 2024);
        assert_eq!(movie.duration, 123_000);
        assert_eq!(movie.duration_string(), "02:03");
        assert_eq!(movie.play_count, 2);
        assert_eq!(movie.last_played_date, 4567);
        assert_eq!(movie.progress, 0.5);
        assert!(movie.favorited);
        assert!(movie.small_artwork_generated);
        assert_eq!(
            movie.small_artwork_mrl.as_deref(),
            Some("file:///tmp/media.jpg")
        );
        assert_eq!(movie.files.len(), 1);
        assert_eq!(movie.tracks.len(), 2);
        assert_eq!(movie.first_video_track, Some(movie.tracks[0].clone()));
        assert_eq!(movie.first_video_track.as_ref().unwrap().video_width, 1920);
        assert_eq!(movie.first_video_track.as_ref().unwrap().video_height, 1080);
        assert_eq!(movie.readable_media_sub_type(), "Movie");
        assert_eq!(
            movie.movie.as_ref().and_then(|m| m.summary.as_deref()),
            Some("Movie summary")
        );
        assert_eq!(
            movie.movie.as_ref().and_then(|m| m.imdb_id.as_deref()),
            Some("tt123")
        );
        assert!(!movie.primary_actionable_detail);
        assert!(!movie.secondary_actionable_detail);
        assert_eq!(movie.primary_actionable_detail_library_item(), None);
        assert_eq!(movie.secondary_actionable_detail_library_item(), None);
        assert_eq!(movie.first_media_item(), Some(movie.clone()));
        assert_eq!(movie.media_items(), vec![movie.clone()]);

        let mut enum_count = 0usize;
        movie.enumerate_media_items_with_block(|child, stop| {
            assert_eq!(child.library_id, movie.library_id);
            assert!(!*stop);
            enum_count += 1;
        });
        assert_eq!(enum_count, 1);

        let mut iter_count = 0usize;
        movie.iterate_media_items_with_block(|child| {
            assert_eq!(child.library_id, movie.library_id);
            iter_count += 1;
        });
        assert_eq!(iter_count, 1);

        let empty_title = test_media_item_with_empty_title(VlcMlMediaSubtype::Movie);
        assert_eq!(empty_title.display_string(), "Unknown item");

        let unknown_video = test_media_item_with_type_and_subtype(
            VlcMlMediaType::Video,
            VlcMlMediaSubtype::Unknown,
        );
        assert_eq!(
            unknown_video.primary_detail_string(&ctx),
            unknown_video.duration_string()
        );
        assert_eq!(unknown_video.readable_media_sub_type(), "Unknown Media Type");

        let audio_unknown = test_media_item_with_type_and_subtype(
            VlcMlMediaType::Audio,
            VlcMlMediaSubtype::Unknown,
        );
        assert_eq!(audio_unknown.readable_media_type(), "Audio");

        let unknown_unknown = test_media_item_with_type_and_subtype(
            VlcMlMediaType::Unknown,
            VlcMlMediaSubtype::Unknown,
        );
        assert_eq!(unknown_unknown.readable_media_type(), "Unknown Media Type");

        let movie_dir = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::Movie,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY.to_string(),
                "Director".to_string(),
            )])),
        );
        assert_eq!(movie_dir.primary_detail_string(&ctx), "Director");

        let movie_empty_dir = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::Movie,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DIRECTOR_KEY.to_string(),
                String::new(),
            )])),
        );
        assert_eq!(
            movie_empty_dir.primary_detail_string(&ctx),
            movie_empty_dir.duration_string()
        );

        let ep_show = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::ShowEpisode,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY.to_string(),
                "Show".to_string(),
            )])),
        );
        assert_eq!(ep_show.primary_detail_string(&ctx), "Show");
        assert_eq!(
            ep_show.secondary_detail_string().as_deref(),
            Some("Season 2, Episode 4")
        );
        assert_eq!(ep_show.readable_media_sub_type(), "Show Episode");
        assert_eq!(ep_show.show_episode.as_ref().unwrap().season_number, 2);
        assert_eq!(ep_show.show_episode.as_ref().unwrap().episode_number, 4);

        let ep_empty_show = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::ShowEpisode,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_SHOW_NAME_KEY.to_string(),
                String::new(),
            )])),
        );
        assert_eq!(
            ep_empty_show.primary_detail_string(&ctx),
            ep_empty_show.duration_string()
        );

        ctx.cached_artist_name = Some("Artist".to_string());
        let album_track = test_media_item_with_subtype(VlcMlMediaSubtype::AlbumTrack);
        assert_eq!(album_track.primary_detail_string(&ctx), "Artist");
        assert_eq!(album_track.readable_media_sub_type(), "Album Track");
        assert_eq!(album_track.artist_id, 7);
        assert_eq!(album_track.album_id, 8);
        assert_eq!(album_track.genre_id, 9);
        assert_eq!(album_track.track_number, 3);
        assert_eq!(album_track.disc_number, 1);
        assert!(album_track.primary_actionable_detail);
        assert!(album_track.secondary_actionable_detail);
        assert_eq!(
            album_track.primary_actionable_detail_library_item(),
            Some(VlcMediaLibraryParentGroupType::Artist)
        );
        assert_eq!(
            album_track.secondary_actionable_detail_library_item(),
            Some(VlcMediaLibraryParentGroupType::Genre)
        );

        ctx.cached_artist_name = None;
        assert_eq!(
            album_track.primary_detail_string(&ctx),
            album_track.duration_string()
        );

        let item_date = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::Unknown,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY.to_string(),
                "2026-09-05".to_string(),
            )])),
        );
        assert_eq!(item_date.secondary_detail_string().as_deref(), Some("2026-09-05"));

        let track_date = test_media_item_with_input_metadata(
            VlcMlMediaSubtype::AlbumTrack,
            Some(HashMap::from([(
                VLC_LIBRARY_DATA_TYPES_TEST_INPUT_ITEM_DATE_KEY.to_string(),
                "2026-09-05".to_string(),
            )])),
        );
        assert_eq!(
            track_date.secondary_detail_string().as_deref(),
            Some("2026-09-05")
        );

        // Secure coding & pasteboard decoding
        assert!(VlcMediaLibraryMediaItem::supports_secure_coding());
        ctx.known_media_items.insert(movie.library_id, movie.clone());
        let encoded = movie.encode_with_coder();
        assert_eq!(
            VlcMediaLibraryMediaItem::decode_int64_from_archive(
                &encoded,
                K_VLC_MEDIA_LIBRARY_MEDIA_ITEM_LIBRARY_ID_KEY
            ),
            Ok(13)
        );
        assert_eq!(
            VlcMediaLibraryMediaItem::init_with_coder(Some(&encoded), &ctx),
            Some(movie.clone())
        );
        assert_eq!(VlcMediaLibraryMediaItem::init_with_coder(None, &ctx), None);
        assert_eq!(
            VlcMediaLibraryMediaItem::media_items_from_pasteboard_data(
                b"not a keyed archive",
                &ctx
            ),
            None
        );
        let unexpected =
            VlcMediaLibraryMediaItem::encode_unexpected_dictionary_archive(&[("unexpected", "root")]);
        assert_eq!(
            VlcMediaLibraryMediaItem::media_items_from_pasteboard_data(&unexpected, &ctx),
            None
        );

        // Empty movie
        let empty_movie = VlcMediaLibraryMovie::from_raw(None);
        assert_eq!(empty_movie.summary, None);
        assert_eq!(empty_movie.imdb_id, None);
        assert_eq!(empty_movie.display_string, None);

        let named_movie = VlcMediaLibraryMovie::from_raw(Some(&VlcMlMediaT {
            psz_title: Some("Movie title".to_string()),
            ..VlcMlMediaT::default()
        }));
        assert_eq!(named_movie.display_string.as_deref(), Some("Movie title"));

        // Dummy item tests
        let mut empty_dummy = VlcMediaLibraryDummyItem::new_with_details("Empty", None, None);
        assert_eq!(empty_dummy.display_string, "Empty");
        assert_eq!(empty_dummy.primary_detail_string, None);
        assert_eq!(empty_dummy.secondary_detail_string, None);
        assert_eq!(empty_dummy.media_items_list, None);
        assert_eq!(empty_dummy.library_id, -1);
        assert!(!empty_dummy.is_file_backed);
        assert_eq!(empty_dummy.set_favorite(true), VLC_EGENERIC);

        let first = test_media_item_with_subtype(VlcMlMediaSubtype::Movie);
        let second = test_media_item_with_subtype(VlcMlMediaSubtype::ShowEpisode);
        let collection = VlcMediaLibraryDummyItem::new_with_media_items(
            "Collection",
            vec![first.clone(), second.clone()],
        );
        assert_eq!(collection.primary_detail_string.as_deref(), Some("2 items"));
        assert_eq!(collection.secondary_detail_string.as_deref(), Some(""));
        assert_eq!(collection.media_items(), vec![first.clone(), second.clone()]);
        assert_eq!(collection.first_media_item(), Some(first.clone()));

        let mut stopped = Vec::new();
        collection.enumerate_media_items_with_block(|item, stop| {
            stopped.push(item.media_sub_type);
            *stop = item.media_sub_type == first.media_sub_type;
        });
        assert_eq!(stopped, vec![VlcMlMediaSubtype::Movie]);

        let mut iterated = Vec::new();
        collection.iterate_media_items_with_block(|item| {
            iterated.push(item.media_sub_type);
        });
        assert_eq!(
            iterated,
            vec![VlcMlMediaSubtype::Movie, VlcMlMediaSubtype::ShowEpisode]
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_files_tracks_and_episodes_mapping() {
        let suite = VlcLibraryDataTypesTest::new();
        suite.test_file_maps_fields();
        suite.test_file_readable_types();
        suite.test_track_maps_fields();
        suite.test_track_readable_types();
        suite.test_track_readable_codec_names();
        suite.test_audio_track_has_no_resolution_label();
        suite.test_track_resolution_labels();
        suite.test_video_track_maps_video_fields();
        suite.test_show_episode_maps_fields();
    }

    #[test]
    fn test_artists_albums_genres_and_relationships() {
        let suite = VlcLibraryDataTypesTest::new();
        suite.test_artist_properties_and_defaults();
        suite.test_album_and_genre_properties_and_defaults();
        suite.test_artist_and_genre_enumeration();
    }

    #[test]
    fn test_shows_groups_playlists_and_entry_points() {
        let suite = VlcLibraryDataTypesTest::new();
        suite.test_show_group_and_playlist_properties();
    }

    #[test]
    fn test_reveal_trash_and_playlist_mutations() {
        let suite = VlcLibraryDataTypesTest::new();
        suite.test_file_backed_reveal_trash_and_playlist_mutations();
    }

    #[test]
    fn test_media_items_coding_and_dummy_items() {
        let suite = VlcLibraryDataTypesTest::new();
        suite.test_media_item_details_subtypes_coding_and_dummy_items();
    }
}
