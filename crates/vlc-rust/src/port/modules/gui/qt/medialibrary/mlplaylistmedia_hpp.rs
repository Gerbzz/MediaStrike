//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylistmedia.hpp`
//! (and its inline interface contract with `mlplaylistmedia.cpp`, `mlmedia.hpp`,
//! `mlvideo.hpp`, and `mlhelper.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlplaylistmedia.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//!   integrated into the `vlc-rust` crate (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Sentinel ID representing an invalid medialibrary item (`INVALID_MLITEMID_ID`).
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Medialibrary parent object type (`vlc_ml_parent_type`).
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

/// Unique medialibrary item identifier (`MLItemId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
}

/// Thumbnail generation/availability status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Medialibrary media kind (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Elementary track type within a medialibrary media item (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

impl From<VlcMlTrackType> for EsCategory {
    fn from(value: VlcMlTrackType) -> Self {
        match value {
            VlcMlTrackType::Unknown => Self::Unknown,
            VlcMlTrackType::Video => Self::Video,
            VlcMlTrackType::Audio => Self::Audio,
            VlcMlTrackType::Subtitle => Self::Spu,
        }
    }
}

/// Medialibrary file role (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    External,
    SoundTrack,
    Subtitles,
    Playlist,
}

/// Video-specific track properties (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMlVideoTrack {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Audio-specific track properties (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcMlAudioTrack {
    pub nb_channels: u32,
    pub sample_rate: u32,
    pub bitrate: u32,
}

/// Medialibrary elementary stream descriptor (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub track_type: VlcMlTrackType,
    pub codec: String,
    pub language: String,
    pub video: VlcMlVideoTrack,
    pub audio: VlcMlAudioTrack,
}

/// Medialibrary file descriptor (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub size: i64,
}

/// Medialibrary thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Medialibrary media record (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub filename: String,
    pub duration_ms: i64,
    pub progress: f64,
    pub play_count: i32,
    pub is_favorite: bool,
    pub last_played_date: i64,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
}

/// Video stream summary exposed to Qt/QML (`VideoDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoDescription {
    codec: String,
    language: String,
    fps: u32,
}

impl VideoDescription {
    pub fn new(codec: impl Into<String>, language: impl Into<String>, fps: u32) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            fps,
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub fn get_fps(&self) -> u32 {
        self.fps
    }
}

/// Audio stream summary exposed to Qt/QML (`AudioDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioDescription {
    codec: String,
    language: String,
    nb_channels: u32,
    sample_rate: u32,
}

impl AudioDescription {
    pub fn new(
        codec: impl Into<String>,
        language: impl Into<String>,
        nb_channels: u32,
        sample_rate: u32,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            nb_channels,
            sample_rate,
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub fn get_nb_channels(&self) -> u32 {
        self.nb_channels
    }

    pub fn get_sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

/// Cached thumbnail MRL and availability state (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Base medialibrary media item (`MLMedia` in `mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMedia {
    id: MlItemId,
    title: String,
    file_name: String,
    small_thumbnail: MlThumbnail,
    banner_thumbnail: MlThumbnail,
    duration: VlcTick,
    progress: f64,
    play_count: i32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl MlMedia {
    pub fn from_ml_media(media: &VlcMlMedia) -> Self {
        let extract_thumbnail = |thumb: &VlcMlThumbnail| -> MlThumbnail {
            let mrl = if thumb.status == VlcMlThumbnailStatus::Available {
                thumb.mrl.clone()
            } else {
                String::new()
            };
            MlThumbnail {
                mrl,
                status: thumb.status,
            }
        };

        let main_mrl = media
            .files
            .iter()
            .find(|file| file.file_type == VlcMlFileType::Main)
            .map(|file| file.mrl.clone())
            .unwrap_or_default();

        let duration = if media.duration_ms > 0 {
            vlc_tick_from_ms(media.duration_ms)
        } else {
            VLC_TICK_INVALID
        };

        Self {
            id: MlItemId::new(media.id, VlcMlParentType::Unknown),
            title: media.title.clone(),
            file_name: media.filename.clone(),
            small_thumbnail: extract_thumbnail(&media.small_thumbnail),
            banner_thumbnail: extract_thumbnail(&media.banner_thumbnail),
            duration,
            progress: media.progress,
            play_count: media.play_count,
            mrl: main_mrl,
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            last_played_date: media.last_played_date,
        }
    }

    pub fn id(&self) -> MlItemId {
        self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    pub fn progress(&self) -> f64 {
        self.progress
    }

    pub fn play_count(&self) -> i32 {
        self.play_count
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    pub fn is_favorite(&self) -> bool {
        self.is_favorite
    }

    pub fn set_is_favorite(&mut self, is_favorite: bool) {
        self.is_favorite = is_favorite;
    }

    pub fn last_played_date(&self) -> i64 {
        self.last_played_date
    }

    pub fn small_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.small_thumbnail.mrl, self.small_thumbnail.status)
    }

    pub fn banner_cover(&self) -> (&str, VlcMlThumbnailStatus) {
        (&self.banner_thumbnail.mrl, self.banner_thumbnail.status)
    }

    pub fn progress_time(&self) -> VlcTick {
        if self.duration <= VLC_TICK_INVALID || self.progress <= 0.0 {
            return VLC_TICK_INVALID;
        }
        (self.duration as f64 * self.progress).round() as VlcTick
    }

    pub fn valid(&self) -> bool {
        self.id.id != INVALID_ML_ITEM_ID
    }
}

/// Playlist media item (`MLPlaylistMedia` in `modules/gui/qt/medialibrary/mlplaylistmedia.hpp`).
///
/// Extends `MlMedia` with cached video/audio stream descriptions, highest
/// resolution label (`"8K"`, `"4K"`, `"HD"`, `"SD"`), and highest surround
/// channel configuration (`"7.1"`, `"5.1"`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlPlaylistMedia {
    media: MlMedia,
    resolution: String,
    channel: String,
    video: Vec<VideoDescription>,
    audio: Vec<AudioDescription>,
}

impl MlPlaylistMedia {
    /// Constructs an `MlPlaylistMedia` from a medialibrary media descriptor (`vlc_ml_media_t`).
    pub fn new(data: &VlcMlMedia) -> Self {
        let media = MlMedia::from_ml_media(data);
        let mut width: u32 = 0;
        let mut height: u32 = 0;
        let mut nb_channels: u32 = 0;
        let mut video = Vec::new();
        let mut audio = Vec::new();

        for track in &data.tracks {
            match track.track_type {
                VlcMlTrackType::Video => {
                    width = width.max(track.video.width);
                    height = height.max(track.video.height);
                    video.push(VideoDescription::new(
                        track.codec.as_str(),
                        track.language.as_str(),
                        track.video.fps_num,
                    ));
                }
                VlcMlTrackType::Audio => {
                    nb_channels = nb_channels.max(track.audio.nb_channels);
                    audio.push(AudioDescription::new(
                        track.codec.as_str(),
                        track.language.as_str(),
                        track.audio.nb_channels,
                        track.audio.sample_rate,
                    ));
                }
                VlcMlTrackType::Unknown | VlcMlTrackType::Subtitle => {}
            }
        }

        let channel = channel_name_from_nb_channels(nb_channels);
        let resolution = resolution_name_from_size(width, height);

        Self {
            media,
            resolution,
            channel,
            video,
            audio,
        }
    }

    /// Returns `true` when the media has `play_count == 1` and `progress <= 0.0`,
    /// matching upstream `MLPlaylistMedia::isNew()`.
    pub fn is_new(&self) -> bool {
        self.media.play_count == 1 && self.media.progress <= 0.0
    }

    /// Updates the cached small cover thumbnail MRL and status.
    pub fn set_small_cover(
        &mut self,
        thumbnail: impl Into<String>,
        status: VlcMlThumbnailStatus,
    ) {
        self.media.small_thumbnail = MlThumbnail {
            mrl: thumbnail.into(),
            status,
        };
    }

    /// Returns the human-readable resolution tag (`"8K"`, `"4K"`, `"HD"`, `"SD"`, or `""`).
    pub fn get_resolution_name(&self) -> &str {
        &self.resolution
    }

    /// Returns the surround channel label (`"7.1"`, `"5.1"`, or `""`).
    pub fn get_channel(&self) -> &str {
        &self.channel
    }

    /// Formats the MRL for UI display (`PrettyDecoded | RemoveUserInfo | PreferLocalFile | NormalizePathSegments`).
    pub fn get_mrl_display(&self) -> String {
        format_mrl_display(&self.media.mrl)
    }

    /// Returns the list of video track descriptions.
    pub fn get_video(&self) -> &[VideoDescription] {
        &self.video
    }

    /// Returns the list of audio track descriptions.
    pub fn get_audio(&self) -> &[AudioDescription] {
        &self.audio
    }

    /// Returns a reference to the underlying `MlMedia` base state.
    pub fn media(&self) -> &MlMedia {
        &self.media
    }

    /// Returns a mutable reference to the underlying `MlMedia` base state.
    pub fn media_mut(&mut self) -> &mut MlMedia {
        &mut self.media
    }
}

impl Deref for MlPlaylistMedia {
    type Target = MlMedia;

    fn deref(&self) -> &Self::Target {
        &self.media
    }
}

impl DerefMut for MlPlaylistMedia {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.media
    }
}

/// Maps channel count to surround layout string (`channelNameFromNbChannels` in `mlhelper.cpp`).
pub fn channel_name_from_nb_channels(nb_channels: u32) -> String {
    if nb_channels >= 8 {
        String::from("7.1")
    } else if nb_channels >= 6 {
        String::from("5.1")
    } else {
        String::new()
    }
}

/// Maps maximum video dimensions to resolution badge (`resolutionNameFromSize` in `mlhelper.cpp`).
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> String {
    if max_width == 0 || max_height == 0 {
        return String::new();
    }

    let real_height = max_width.min(max_height);
    let real_width = max_width.max(max_height) as f64;

    if real_height >= 4320 || real_width >= 4320.0 * (16.0 / 9.0) {
        String::from("8K")
    } else if real_height >= 2160 || real_width >= 2160.0 * (16.0 / 9.0) {
        String::from("4K")
    } else if real_height >= 1080 || real_width >= 1080.0 * (16.0 / 9.0) {
        String::from("HD")
    } else if real_height >= 540 || real_width >= 540.0 * (16.0 / 9.0) {
        String::from("SD")
    } else {
        String::new()
    }
}

/// Formats a MRL for display, emulating Qt's `QUrl::toString` flags:
/// `QUrl::PrettyDecoded | QUrl::RemoveUserInfo | QUrl::PreferLocalFile | QUrl::NormalizePathSegments`.
pub fn format_mrl_display(mrl: &str) -> String {
    if mrl.is_empty() {
        return String::new();
    }

    let Some(scheme_end) = mrl.find("://") else {
        return percent_decode(&normalize_path_segments(mrl));
    };

    let scheme = &mrl[..scheme_end];
    if !is_valid_scheme(scheme) {
        return percent_decode(&normalize_path_segments(mrl));
    }

    let rest = &mrl[scheme_end + 3..];
    let (authority_and_path, suffix) = split_query_fragment(rest);
    let (authority, path) = match authority_and_path.find('/') {
        Some(idx) => (&authority_and_path[..idx], &authority_and_path[idx..]),
        None => (authority_and_path, ""),
    };

    // QUrl::RemoveUserInfo strips everything up to the last '@' in the authority.
    let host_part = match authority.rfind('@') {
        Some(idx) => &authority[idx + 1..],
        None => authority,
    };

    let normalized_path = normalize_path_segments(path);
    let decoded_path = percent_decode(&normalized_path);

    // QUrl::PreferLocalFile converts local `file://` URLs (empty or localhost host, no query/fragment).
    if scheme.eq_ignore_ascii_case("file")
        && (host_part.is_empty() || host_part.eq_ignore_ascii_case("localhost"))
        && suffix.is_empty()
    {
        return strip_windows_drive_leading_slash(&decoded_path);
    }

    let decoded_suffix = percent_decode(suffix);
    format!("{scheme}://{host_part}{decoded_path}{decoded_suffix}")
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn split_query_fragment(input: &str) -> (&str, &str) {
    let split_idx = input
        .find(['?', '#'])
        .unwrap_or(input.len());
    (&input[..split_idx], &input[split_idx..])
}

fn normalize_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    let rooted = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(&last) = stack.last() {
                    if last != ".." {
                        stack.pop();
                    } else if !rooted {
                        stack.push("..");
                    }
                } else if !rooted {
                    stack.push("..");
                }
            }
            other => stack.push(other),
        }
    }

    let mut out = String::new();
    if rooted {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !stack.is_empty() {
        out.push('/');
    }
    out
}

fn strip_windows_drive_leading_slash(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        return path[1..].to_string();
    }
    path.to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Video,
            title: String::from("Sample Concert"),
            filename: String::from("concert.mkv"),
            duration_ms: 120_000,
            progress: 0.0,
            play_count: 1,
            is_favorite: false,
            last_played_date: 1_700_000_000,
            small_thumbnail: VlcMlThumbnail {
                mrl: String::from("file:///thumbs/42.jpg"),
                status: VlcMlThumbnailStatus::Available,
            },
            banner_thumbnail: VlcMlThumbnail {
                mrl: String::from("file:///thumbs/ignored.jpg"),
                status: VlcMlThumbnailStatus::Missing,
            },
            files: vec![VlcMlFile {
                mrl: String::from("file:///media/./Movies/../Concert%20Live.mkv"),
                file_type: VlcMlFileType::Main,
                size: 4_096,
            }],
            tracks: vec![
                VlcMlMediaTrack {
                    track_type: VlcMlTrackType::Video,
                    codec: String::from("hevc"),
                    language: String::from("und"),
                    video: VlcMlVideoTrack {
                        width: 3840,
                        height: 2160,
                        fps_num: 60,
                        fps_den: 1,
                        ..Default::default()
                    },
                    audio: VlcMlAudioTrack::default(),
                },
                VlcMlMediaTrack {
                    track_type: VlcMlTrackType::Audio,
                    codec: String::from("eac3"),
                    language: String::from("eng"),
                    video: VlcMlVideoTrack::default(),
                    audio: VlcMlAudioTrack {
                        nb_channels: 6,
                        sample_rate: 48_000,
                        bitrate: 640_000,
                    },
                },
                VlcMlMediaTrack {
                    track_type: VlcMlTrackType::Audio,
                    codec: String::from("dts"),
                    language: String::from("jpn"),
                    video: VlcMlVideoTrack::default(),
                    audio: VlcMlAudioTrack {
                        nb_channels: 8,
                        sample_rate: 96_000,
                        bitrate: 1_536_000,
                    },
                },
            ],
        }
    }

    #[test]
    fn constructs_track_summaries_resolution_and_channels() {
        let pm = MlPlaylistMedia::new(&sample_media());

        assert_eq!(pm.get_resolution_name(), "4K");
        assert_eq!(pm.get_channel(), "7.1");
        assert_eq!(pm.get_video().len(), 1);
        assert_eq!(pm.get_video()[0].get_codec(), "hevc");
        assert_eq!(pm.get_video()[0].get_language(), "und");
        assert_eq!(pm.get_video()[0].get_fps(), 60);

        assert_eq!(pm.get_audio().len(), 2);
        assert_eq!(pm.get_audio()[0].get_nb_channels(), 6);
        assert_eq!(pm.get_audio()[1].get_codec(), "dts");
        assert_eq!(pm.get_audio()[1].get_sample_rate(), 96_000);

        assert_eq!(resolution_name_from_size(7680, 4320), "8K");
        assert_eq!(resolution_name_from_size(1920, 800), "HD");
        assert_eq!(resolution_name_from_size(960, 540), "SD");
        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(2), "");
    }

    #[test]
    fn is_new_and_cover_updates_follow_upstream_rules() {
        let mut raw = sample_media();
        let mut pm = MlPlaylistMedia::new(&raw);

        assert!(pm.is_new());
        assert!(pm.valid());
        assert_eq!(pm.small_cover(), ("file:///thumbs/42.jpg", VlcMlThumbnailStatus::Available));
        assert_eq!(pm.banner_cover(), ("", VlcMlThumbnailStatus::Missing));

        pm.set_small_cover("file:///thumbs/new.png", VlcMlThumbnailStatus::Failure);
        assert_eq!(pm.small_cover(), ("file:///thumbs/new.png", VlcMlThumbnailStatus::Failure));

        raw.progress = 0.25;
        let pm_progressed = MlPlaylistMedia::new(&raw);
        assert!(!pm_progressed.is_new());

        raw.progress = 0.0;
        raw.play_count = 0;
        let pm_unplayed = MlPlaylistMedia::new(&raw);
        assert!(!pm_unplayed.is_new());
    }

    #[test]
    fn mrl_display_decodes_normalizes_and_strips_userinfo() {
        let pm = MlPlaylistMedia::new(&sample_media());
        assert_eq!(pm.get_mrl_display(), "/media/Concert Live.mkv");

        assert_eq!(
            format_mrl_display("file:///C:/Users/Alice/./Videos/../clip%201.mp4"),
            "C:/Users/Alice/clip 1.mp4"
        );
        assert_eq!(
            format_mrl_display("https://user:secret@cdn.example.com:8443/v1/./a/../track%202.opus?dl=1"),
            "https://cdn.example.com:8443/v1/track 2.opus?dl=1"
        );
        assert_eq!(format_mrl_display(""), "");
    }

    #[test]
    fn duration_progress_time_and_es_category_conversion() {
        let mut raw = sample_media();
        raw.progress = 0.5;
        let pm = MlPlaylistMedia::new(&raw);

        assert_eq!(pm.duration(), vlc_tick_from_ms(120_000));
        assert_eq!(pm.progress_time(), vlc_tick_from_ms(60_000));
        assert_eq!(EsCategory::from(VlcMlTrackType::Video), EsCategory::Video);
        assert_eq!(EsCategory::from(VlcMlTrackType::Audio), EsCategory::Audio);
        assert_eq!(EsCategory::from(VlcMlTrackType::Subtitle), EsCategory::Spu);
        assert_eq!(EsCategory::from(VlcMlTrackType::Unknown), EsCategory::Unknown);
    }
}
