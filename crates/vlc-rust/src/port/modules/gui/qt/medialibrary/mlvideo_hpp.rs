//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideo.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlvideo.hpp`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Invalid medialibrary item identifier matching `INVALID_MLITEMID_ID`.
pub const INVALID_ML_ITEM_ID: i64 = 0;

/// Media category in the VLC medialibrary (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    External,
    Stream,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    Crash,
    PersistentFailure,
    NotGenerated,
}

/// Media file role (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    External,
    Soundtrack,
    Subtitles,
    Playlist,
    Disc,
}

/// Elementary stream track kind (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// File entry attached to a medialibrary media item (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub size: i64,
    pub is_removable: bool,
    pub is_external: bool,
    pub is_present: bool,
}

/// Video-specific track parameters (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlVideoTrack {
    pub width: u32,
    pub height: u32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Audio-specific track parameters (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAudioTrack {
    pub nb_channels: u32,
    pub sample_rate: u32,
    pub bitrate: u32,
}

/// Subtitle-specific track parameters (`vlc_ml_media_track_t::s`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlSubtitleTrack {
    pub encoding: String,
}

/// Track-type-specific payload in `VlcMlMediaTrack`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcMlTrackData {
    #[default]
    Unknown,
    Video(VlcMlVideoTrack),
    Audio(VlcMlAudioTrack),
    Subtitle(VlcMlSubtitleTrack),
}

/// Track entry attached to a medialibrary media item (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub data: VlcMlTrackData,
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

/// Cached thumbnail state (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

impl MlThumbnail {
    fn from_ml(thumbnail: &VlcMlThumbnail) -> Self {
        let mrl = if thumbnail.status == VlcMlThumbnailStatus::Available {
            thumbnail.mrl.clone()
        } else {
            String::new()
        };
        Self {
            mrl,
            status: thumbnail.status,
        }
    }
}

/// Base medialibrary item metadata (`MLMedia` from `mlmedia.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlMedia {
    id: i64,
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

impl Default for MlMedia {
    fn default() -> Self {
        Self {
            id: INVALID_ML_ITEM_ID,
            title: String::new(),
            file_name: String::new(),
            small_thumbnail: MlThumbnail::default(),
            banner_thumbnail: MlThumbnail::default(),
            duration: VLC_TICK_INVALID,
            progress: 0.0,
            play_count: 0,
            mrl: String::new(),
            media_type: VlcMlMediaType::Unknown,
            is_favorite: false,
            last_played_date: 0,
        }
    }
}

impl MlMedia {
    /// Construct an `MlMedia` from a `VlcMlMedia` record.
    pub fn from_ml(media: &VlcMlMedia) -> Self {
        let main_mrl = media
            .files
            .iter()
            .find(|f| f.file_type == VlcMlFileType::Main)
            .map(|f| f.mrl.clone())
            .unwrap_or_default();

        let duration = if media.duration_ms > 0 {
            vlc_tick_from_ms(media.duration_ms)
        } else {
            VLC_TICK_INVALID
        };

        Self {
            id: media.id,
            title: media.title.clone(),
            file_name: media.filename.clone(),
            small_thumbnail: MlThumbnail::from_ml(&media.small_thumbnail),
            banner_thumbnail: MlThumbnail::from_ml(&media.banner_thumbnail),
            duration,
            progress: media.progress,
            play_count: media.play_count,
            mrl: main_mrl,
            media_type: media.media_type,
            is_favorite: media.is_favorite,
            last_played_date: media.last_played_date,
        }
    }

    pub fn id(&self) -> i64 {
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
        self.id != INVALID_ML_ITEM_ID
    }
}

/// Video elementary stream description (`VideoDescription` in `mlvideo.hpp`).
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

/// Audio elementary stream description (`AudioDescription` in `mlvideo.hpp`).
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

/// Subtitle elementary stream description (`SubtitleDescription` in `mlvideo.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubtitleDescription {
    codec: String,
    language: String,
    description: String,
    encoding: String,
}

impl SubtitleDescription {
    pub fn new(
        codec: impl Into<String>,
        language: impl Into<String>,
        description: impl Into<String>,
        encoding: impl Into<String>,
    ) -> Self {
        Self {
            codec: codec.into(),
            language: language.into(),
            description: description.into(),
            encoding: encoding.into(),
        }
    }

    pub fn get_codec(&self) -> &str {
        &self.codec
    }

    pub fn get_language(&self) -> &str {
        &self.language
    }

    pub fn get_description(&self) -> &str {
        &self.description
    }

    pub fn get_encoding(&self) -> &str {
        &self.encoding
    }
}

/// Medialibrary video item (`MLVideo` in `mlvideo.hpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct MlVideo {
    media: MlMedia,
    is_new: bool,
    resolution: String,
    channel: String,
    file_size: i64,
    audio_desc: Vec<AudioDescription>,
    video_desc: Vec<VideoDescription>,
    subtitle_desc: Vec<SubtitleDescription>,
}

impl Deref for MlVideo {
    type Target = MlMedia;

    fn deref(&self) -> &Self::Target {
        &self.media
    }
}

impl DerefMut for MlVideo {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.media
    }
}

impl MlVideo {
    /// Construct an `MlVideo` from a `VlcMlMedia` record.
    ///
    /// Mirrors `MLVideo::MLVideo(const vlc_ml_media_t *data)`, enforcing that
    /// `data.media_type` is `Video` or `Unknown`.
    pub fn new(data: &VlcMlMedia) -> VlcResult<Self> {
        if !matches!(
            data.media_type,
            VlcMlMediaType::Video | VlcMlMediaType::Unknown
        ) {
            return Err(VlcError::InvalidArg(format!(
                "expected Video or Unknown media type, got {:?}",
                data.media_type
            )));
        }

        let media = MlMedia::from_ml(data);
        let is_new = media.play_count() == 0 && media.progress() <= 0.0;

        let mut num_channel: u32 = 0;
        let mut max_width: u32 = 0;
        let mut max_height: u32 = 0;
        let mut audio_desc = Vec::new();
        let mut video_desc = Vec::new();
        let mut subtitle_desc = Vec::new();

        for track in &data.tracks {
            match track.track_type {
                VlcMlTrackType::Audio => {
                    let (nb_channels, sample_rate) = match &track.data {
                        VlcMlTrackData::Audio(a) => (a.nb_channels, a.sample_rate),
                        _ => (0, 0),
                    };
                    num_channel = num_channel.max(nb_channels);
                    audio_desc.push(AudioDescription::new(
                        track.codec.clone(),
                        track.language.clone(),
                        nb_channels,
                        sample_rate,
                    ));
                }
                VlcMlTrackType::Video => {
                    let (width, height, fps_num) = match &track.data {
                        VlcMlTrackData::Video(v) => (v.width, v.height, v.fps_num),
                        _ => (0, 0, 0),
                    };
                    max_width = max_width.max(width);
                    max_height = max_height.max(height);
                    video_desc.push(VideoDescription::new(
                        track.codec.clone(),
                        track.language.clone(),
                        fps_num,
                    ));
                }
                VlcMlTrackType::Subtitle => {
                    let encoding = match &track.data {
                        VlcMlTrackData::Subtitle(s) => s.encoding.clone(),
                        _ => String::new(),
                    };
                    subtitle_desc.push(SubtitleDescription::new(
                        track.codec.clone(),
                        track.language.clone(),
                        track.description.clone(),
                        encoding,
                    ));
                }
                VlcMlTrackType::Unknown => {}
            }
        }

        let file_size = data
            .files
            .iter()
            .find(|file| file.file_type == VlcMlFileType::Main)
            .map(|file| file.size)
            .unwrap_or(0);

        let channel = channel_name_from_nb_channels(num_channel);
        let resolution = resolution_name_from_size(max_width, max_height);

        Ok(Self {
            media,
            is_new,
            resolution,
            channel,
            file_size,
            audio_desc,
            video_desc,
            subtitle_desc,
        })
    }

    pub fn media(&self) -> &MlMedia {
        &self.media
    }

    pub fn is_new(&self) -> bool {
        self.is_new
    }

    pub fn set_is_new(&mut self, is_new: bool) {
        self.is_new = is_new;
    }

    pub fn set_small_cover(&mut self, status: VlcMlThumbnailStatus, mrl: impl Into<String>) {
        self.media.small_thumbnail = MlThumbnail {
            mrl: mrl.into(),
            status,
        };
    }

    pub fn get_resolution_name(&self) -> &str {
        &self.resolution
    }

    pub fn get_channel(&self) -> &str {
        &self.channel
    }

    /// Return a user-facing MRL matching Qt's
    /// `QUrl::PrettyDecoded | QUrl::RemoveUserInfo | QUrl::PreferLocalFile | QUrl::NormalizePathSegments`.
    pub fn get_display_mrl(&self) -> String {
        format_display_mrl(self.media.mrl())
    }

    pub fn get_file_size(&self) -> i64 {
        self.file_size
    }

    pub fn get_audio_desc(&self) -> &[AudioDescription] {
        &self.audio_desc
    }

    pub fn get_video_desc(&self) -> &[VideoDescription] {
        &self.video_desc
    }

    pub fn get_subtitle_desc(&self) -> &[SubtitleDescription] {
        &self.subtitle_desc
    }
}

/// Map audio channel count to a surround badge label (`channelNameFromNbChannels`).
pub fn channel_name_from_nb_channels(nb_channels: u32) -> String {
    if nb_channels >= 8 {
        "7.1".to_owned()
    } else if nb_channels >= 6 {
        "5.1".to_owned()
    } else {
        String::new()
    }
}

/// Map video dimensions to a resolution badge label (`resolutionNameFromSize`).
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> String {
    if max_width == 0 || max_height == 0 {
        return String::new();
    }

    let (real_height, real_width) = if max_height < max_width {
        (max_height, max_width)
    } else {
        (max_width, max_height)
    };

    let h = real_height as f64;
    let w = real_width as f64;
    if h >= 4320.0 || w >= 4320.0 * (16.0 / 9.0) {
        "8K".to_owned()
    } else if h >= 2160.0 || w >= 2160.0 * (16.0 / 9.0) {
        "4K".to_owned()
    } else if h >= 1080.0 || w >= 1080.0 * (16.0 / 9.0) {
        "HD".to_owned()
    } else if h >= 540.0 || w >= 540.0 * (16.0 / 9.0) {
        "SD".to_owned()
    } else {
        String::new()
    }
}

/// Format a raw MRL for display: percent-decode, strip authority userinfo,
/// prefer local path for `file://` URLs, and normalize `.`/`..` path segments.
fn format_display_mrl(mrl: &str) -> String {
    if mrl.is_empty() {
        return String::new();
    }

    let (base, suffix) = split_query_fragment(mrl);

    if let Some(after_scheme) = strip_file_scheme(base) {
        let local = strip_file_authority(after_scheme);
        let decoded = percent_decode_utf8(local);
        return normalize_path_segments(&decoded);
    }

    let normalized = if let Some(scheme_pos) = base.find("://") {
        let scheme = &base[..scheme_pos + 3];
        let rest = &base[scheme_pos + 3..];
        let (authority, path) = match rest.find('/') {
            Some(slash) => (&rest[..slash], &rest[slash..]),
            None => (rest, ""),
        };
        let clean_authority = match authority.rfind('@') {
            Some(at) => &authority[at + 1..],
            None => authority,
        };
        let clean_path = if path.is_empty() {
            String::new()
        } else {
            normalize_path_segments(&percent_decode_utf8(path))
        };
        format!("{scheme}{clean_authority}{clean_path}")
    } else {
        normalize_path_segments(&percent_decode_utf8(base))
    };

    if suffix.is_empty() {
        normalized
    } else {
        format!("{normalized}{}", percent_decode_utf8(suffix))
    }
}

fn split_query_fragment(url: &str) -> (&str, &str) {
    let split_idx = url.find(['?', '#']).unwrap_or(url.len());
    (&url[..split_idx], &url[split_idx..])
}

fn strip_file_scheme(url: &str) -> Option<&str> {
    if url.len() >= 7 && url[..7].eq_ignore_ascii_case("file://") {
        Some(&url[7..])
    } else {
        None
    }
}

fn strip_file_authority(after_scheme: &str) -> &str {
    if let Some(rest) = after_scheme.strip_prefix("localhost/") {
        return &after_scheme[after_scheme.len() - rest.len() - 1..];
    }
    // Windows drive-letter URL such as `file:///C:/dir/file.mp4` -> `C:/dir/file.mp4`
    if let Some(without_slash) = after_scheme.strip_prefix('/') {
        let bytes = without_slash.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return without_slash;
        }
    }
    after_scheme
}

fn percent_decode_utf8(input: &str) -> String {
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
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_path_segments(path: &str) -> String {
    let is_abs = path.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    let mut has_drive_prefix = false;

    for (idx, seg) in path.split('/').enumerate() {
        if idx == 0 && seg.len() == 2 && seg.as_bytes()[0].is_ascii_alphabetic() && seg.as_bytes()[1] == b':' {
            has_drive_prefix = true;
            stack.push(seg);
            continue;
        }
        match seg {
            "" | "." => {}
            ".." => {
                let min_len = usize::from(has_drive_prefix);
                if stack.len() > min_len {
                    stack.pop();
                } else if !is_abs && !has_drive_prefix {
                    stack.push("..");
                }
            }
            _ => stack.push(seg),
        }
    }

    let joined = stack.join("/");
    if is_abs {
        format!("/{joined}")
    } else {
        joined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Video,
            title: "Sample Film".to_owned(),
            filename: "sample_film.mkv".to_owned(),
            duration_ms: 120_000,
            progress: 0.0,
            play_count: 0,
            is_favorite: true,
            last_played_date: 1_700_000_000,
            small_thumbnail: VlcMlThumbnail {
                mrl: "file:///thumbs/small.jpg".to_owned(),
                status: VlcMlThumbnailStatus::Available,
            },
            banner_thumbnail: VlcMlThumbnail {
                mrl: "file:///thumbs/missing.jpg".to_owned(),
                status: VlcMlThumbnailStatus::Missing,
            },
            files: vec![
                VlcMlFile {
                    mrl: "file:///media/movies/./Sample%20Film%20(2024)/../Sample%20Film.mkv"
                        .to_owned(),
                    file_type: VlcMlFileType::Main,
                    size: 1_048_576,
                    is_removable: false,
                    is_external: false,
                    is_present: true,
                },
                VlcMlFile {
                    mrl: "file:///media/movies/Sample.srt".to_owned(),
                    file_type: VlcMlFileType::Subtitles,
                    size: 2048,
                    is_removable: false,
                    is_external: true,
                    is_present: true,
                },
            ],
            tracks: vec![
                VlcMlMediaTrack {
                    codec: "hevc".to_owned(),
                    language: "und".to_owned(),
                    description: String::new(),
                    track_type: VlcMlTrackType::Video,
                    bitrate: 8_000_000,
                    data: VlcMlTrackData::Video(VlcMlVideoTrack {
                        width: 3840,
                        height: 2160,
                        fps_num: 24,
                        fps_den: 1,
                        sar_num: 1,
                        sar_den: 1,
                    }),
                },
                VlcMlMediaTrack {
                    codec: "eac3".to_owned(),
                    language: "eng".to_owned(),
                    description: String::new(),
                    track_type: VlcMlTrackType::Audio,
                    bitrate: 640_000,
                    data: VlcMlTrackData::Audio(VlcMlAudioTrack {
                        nb_channels: 6,
                        sample_rate: 48_000,
                        bitrate: 640_000,
                    }),
                },
                VlcMlMediaTrack {
                    codec: "subrip".to_owned(),
                    language: "eng".to_owned(),
                    description: "English SDH".to_owned(),
                    track_type: VlcMlTrackType::Subtitle,
                    bitrate: 0,
                    data: VlcMlTrackData::Subtitle(VlcMlSubtitleTrack {
                        encoding: "UTF-8".to_owned(),
                    }),
                },
            ],
        }
    }

    #[test]
    fn constructs_mlvideo_tracks_and_badges() {
        let media = sample_video_media();
        let mut video = MlVideo::new(&media).expect("video media should construct");

        assert!(video.valid());
        assert!(video.is_new());
        assert_eq!(video.get_resolution_name(), "4K");
        assert_eq!(video.get_channel(), "5.1");
        assert_eq!(video.get_file_size(), 1_048_576);
        assert_eq!(video.get_display_mrl(), "/media/movies/Sample Film.mkv");

        assert_eq!(video.get_video_desc().len(), 1);
        assert_eq!(video.get_video_desc()[0].get_codec(), "hevc");
        assert_eq!(video.get_video_desc()[0].get_language(), "und");
        assert_eq!(video.get_video_desc()[0].get_fps(), 24);

        assert_eq!(video.get_audio_desc().len(), 1);
        assert_eq!(video.get_audio_desc()[0].get_codec(), "eac3");
        assert_eq!(video.get_audio_desc()[0].get_language(), "eng");
        assert_eq!(video.get_audio_desc()[0].get_nb_channels(), 6);
        assert_eq!(video.get_audio_desc()[0].get_sample_rate(), 48_000);

        assert_eq!(video.get_subtitle_desc().len(), 1);
        assert_eq!(video.get_subtitle_desc()[0].get_codec(), "subrip");
        assert_eq!(video.get_subtitle_desc()[0].get_language(), "eng");
        assert_eq!(video.get_subtitle_desc()[0].get_description(), "English SDH");
        assert_eq!(video.get_subtitle_desc()[0].get_encoding(), "UTF-8");

        video.set_is_new(false);
        assert!(!video.is_new());

        video.set_small_cover(VlcMlThumbnailStatus::Available, "file:///thumbs/new.png");
        assert_eq!(
            video.small_cover(),
            ("file:///thumbs/new.png", VlcMlThumbnailStatus::Available)
        );
        assert_eq!(video.banner_cover(), ("", VlcMlThumbnailStatus::Missing));
    }

    #[test]
    fn rejects_non_video_media_type() {
        let mut media = sample_video_media();
        media.media_type = VlcMlMediaType::Audio;
        let err = MlVideo::new(&media).expect_err("audio media type must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn resolution_and_channel_thresholds() {
        assert_eq!(channel_name_from_nb_channels(8), "7.1");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(2), "");

        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(resolution_name_from_size(7680, 4320), "8K");
        assert_eq!(resolution_name_from_size(2160, 3840), "4K");
        assert_eq!(resolution_name_from_size(1920, 1080), "HD");
        assert_eq!(resolution_name_from_size(960, 540), "SD");
        assert_eq!(resolution_name_from_size(640, 360), "");
    }

    #[test]
    fn display_mrl_strips_userinfo_and_decodes() {
        let mut media = sample_video_media();
        media.play_count = 2;
        media.progress = 0.5;
        media.files = vec![VlcMlFile {
            mrl: "https://user:pass@cdn.example.com/videos/./clip%20one.mp4?token=abc"
                .to_owned(),
            file_type: VlcMlFileType::Main,
            size: 4096,
            is_removable: false,
            is_external: false,
            is_present: true,
        }];

        let video = MlVideo::new(&media).expect("video should construct");
        assert!(!video.is_new());
        assert_eq!(
            video.get_display_mrl(),
            "https://cdn.example.com/videos/clip one.mp4?token=abc"
        );
        assert_eq!(video.progress_time(), vlc_tick_from_ms(60_000));
    }
}
