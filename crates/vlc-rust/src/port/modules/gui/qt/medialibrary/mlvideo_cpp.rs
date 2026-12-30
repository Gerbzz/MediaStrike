//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlvideo.cpp`.
//!
//! Upstream provenance:
//! - `modules/gui/qt/medialibrary/mlvideo.cpp` (GPL-2.0-or-later, Copyright (C) 2019 VLC authors and VideoLAN)
//! - Companion declarations/helpers from `mlvideo.hpp`, `mlmedia.hpp`, `mlhelper.cpp`, and
//!   `include/vlc_media_library.h` (LGPL-2.1-or-later / GPL-2.0-or-later) are self-contained here
//!   so this module compiles independently with only `std` and `crate::prelude::*`.

use crate::prelude::*;

/// Sentinel ID for an invalid media-library item (`INVALID_MLITEMID_ID`).
pub const INVALID_MLITEM_ID: i64 = 0;

/// Media-library media category (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media-library file role (`vlc_ml_file_type_t`).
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

/// Media-library elementary track type (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Media-library thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Stored thumbnail state on `MLMedia` (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Media-library file entry (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: VlcMlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Type-specific track payload mirroring the union in `vlc_ml_media_track_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcMlTrackData {
    #[default]
    Unknown,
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
        encoding: String,
    },
}

/// Media-library track descriptor (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
    pub data: VlcMlTrackData,
}

/// Media-library media record (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    /// Duration in milliseconds (`i_duration`).
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f64,
    pub last_played_date: i64,
    pub title: String,
    pub filename: String,
    pub small_thumbnail: VlcMlThumbnail,
    pub banner_thumbnail: VlcMlThumbnail,
    pub is_favorite: bool,
    pub is_public: bool,
}

/// Video track description exposed to Qt/QML (`VideoDescription`).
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

/// Audio track description exposed to Qt/QML (`AudioDescription`).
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

/// Subtitle track description exposed to Qt/QML (`SubtitleDescription`).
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

/// Base media-library item state (`MLMedia`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMedia {
    id: i64,
    title: String,
    file_name: String,
    small_thumbnail: MlThumbnail,
    banner_thumbnail: MlThumbnail,
    duration_ms: i64,
    duration_ticks: VlcTick,
    progress: f64,
    play_count: u32,
    mrl: String,
    media_type: VlcMlMediaType,
    is_favorite: bool,
    last_played_date: i64,
}

impl MlMedia {
    /// Constructs `MlMedia` from a `VlcMlMedia` record, matching `MLMedia::MLMedia`.
    pub fn from_vlc_media(media: &VlcMlMedia) -> Self {
        let extract_thumb = |thumb: &VlcMlThumbnail| -> MlThumbnail {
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

        let duration_ticks = if media.duration_ms > 0 {
            vlc_tick_from_ms(media.duration_ms)
        } else {
            VLC_TICK_INVALID
        };

        Self {
            id: media.id,
            title: media.title.clone(),
            file_name: media.filename.clone(),
            small_thumbnail: extract_thumb(&media.small_thumbnail),
            banner_thumbnail: extract_thumb(&media.banner_thumbnail),
            duration_ms: media.duration_ms,
            duration_ticks,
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

    pub fn valid(&self) -> bool {
        self.id != INVALID_MLITEM_ID
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    pub fn duration_ms(&self) -> i64 {
        self.duration_ms
    }

    pub fn duration_ticks(&self) -> VlcTick {
        self.duration_ticks
    }

    pub fn progress(&self) -> f64 {
        self.progress
    }

    pub fn progress_ticks(&self) -> VlcTick {
        if self.duration_ticks == VLC_TICK_INVALID || self.progress <= 0.0 {
            return VLC_TICK_INVALID;
        }
        (self.duration_ticks as f64 * self.progress).round() as VlcTick
    }

    pub fn play_count(&self) -> u32 {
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
}

/// Video media-library item (`MLVideo`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlVideo {
    pub media: MlMedia,
    is_new: bool,
    resolution: String,
    channel: String,
    file_size: i64,
    audio_desc: Vec<AudioDescription>,
    video_desc: Vec<VideoDescription>,
    subtitle_desc: Vec<SubtitleDescription>,
}

impl MlVideo {
    /// Constructs an `MlVideo` from a `VlcMlMedia` record (`MLVideo::MLVideo`).
    ///
    /// Upstream asserts `data->i_type == VLC_ML_MEDIA_TYPE_VIDEO || data->i_type == VLC_ML_MEDIA_TYPE_UNKNOWN`.
    /// Returns `Err(VlcError::InvalidArg)` if `media_type` is `VlcMlMediaType::Audio`.
    pub fn from_media(data: &VlcMlMedia) -> VlcResult<Self> {
        if !matches!(
            data.media_type,
            VlcMlMediaType::Video | VlcMlMediaType::Unknown
        ) {
            return Err(VlcError::InvalidArg(format!(
                "expected video or unknown media type, got {:?}",
                data.media_type
            )));
        }

        let media = MlMedia::from_vlc_media(data);
        let is_new = media.play_count == 0 && media.progress <= 0.0;

        let mut num_channel: u32 = 0;
        let mut max_width: u32 = 0;
        let mut max_height: u32 = 0;
        let mut audio_desc = Vec::new();
        let mut video_desc = Vec::new();
        let mut subtitle_desc = Vec::new();

        for track in &data.tracks {
            match track.track_type {
                VlcMlTrackType::Audio => {
                    if let VlcMlTrackData::Audio {
                        nb_channels,
                        sample_rate,
                    } = track.data
                    {
                        num_channel = num_channel.max(nb_channels);
                        audio_desc.push(AudioDescription::new(
                            track.codec.clone(),
                            track.language.clone(),
                            nb_channels,
                            sample_rate,
                        ));
                    }
                }
                VlcMlTrackType::Video => {
                    if let VlcMlTrackData::Video {
                        height,
                        width,
                        fps_num,
                        ..
                    } = track.data
                    {
                        max_width = max_width.max(width);
                        max_height = max_height.max(height);
                        video_desc.push(VideoDescription::new(
                            track.codec.clone(),
                            track.language.clone(),
                            fps_num,
                        ));
                    }
                }
                VlcMlTrackType::Subtitle => {
                    let encoding = match &track.data {
                        VlcMlTrackData::Subtitle { encoding } => encoding.clone(),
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

        let mut file_size: i64 = 0;
        for file in &data.files {
            if file.file_type == VlcMlFileType::Main {
                file_size = file.size;
                break;
            }
        }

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

    /// Formats the MRL for UI display (`MLVideo::getDisplayMRL`), mirroring
    /// `QUrl::PrettyDecoded | QUrl::RemoveUserInfo | QUrl::PreferLocalFile | QUrl::NormalizePathSegments`.
    pub fn get_display_mrl(&self) -> String {
        format_display_mrl(&self.media.mrl)
    }

    pub fn get_file_size(&self) -> i64 {
        self.file_size
    }

    pub fn get_resolution_name(&self) -> &str {
        &self.resolution
    }

    pub fn get_channel(&self) -> &str {
        &self.channel
    }

    pub fn get_video_desc(&self) -> &[VideoDescription] {
        &self.video_desc
    }

    pub fn get_subtitle_desc(&self) -> &[SubtitleDescription] {
        &self.subtitle_desc
    }

    pub fn get_audio_desc(&self) -> &[AudioDescription] {
        &self.audio_desc
    }
}

/// Maps channel count to a surround label (`channelNameFromNbChannels` in `mlhelper.cpp`).
pub fn channel_name_from_nb_channels(nb_channels: u32) -> String {
    if nb_channels >= 8 {
        String::from("7.1")
    } else if nb_channels >= 6 {
        String::from("5.1")
    } else {
        String::new()
    }
}

/// Maps maximum video dimensions to a resolution tier label (`resolutionNameFromSize` in `mlhelper.cpp`).
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> String {
    if max_width == 0 || max_height == 0 {
        return String::new();
    }

    let real_height = max_height.min(max_width);
    let real_width = max_height.max(max_width) as f64;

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

/// Formats an MRL according to `QUrl::PrettyDecoded | QUrl::RemoveUserInfo | QUrl::PreferLocalFile | QUrl::NormalizePathSegments`.
pub fn format_display_mrl(mrl: &str) -> String {
    if mrl.is_empty() {
        return String::new();
    }

    let Some(scheme_end) = mrl.find("://") else {
        return normalize_path_segments(&pretty_decode_utf8(mrl), false);
    };

    let scheme = &mrl[..scheme_end];
    let after_scheme = &mrl[scheme_end + 3..];

    // Split off fragment and query so path normalization only operates on the path component.
    let (before_frag, fragment) = match after_scheme.find('#') {
        Some(idx) => (&after_scheme[..idx], Some(&after_scheme[idx..])),
        None => (after_scheme, None),
    };
    let (authority_and_path, query) = match before_frag.find('?') {
        Some(idx) => (&before_frag[..idx], Some(&before_frag[idx..])),
        None => (before_frag, None),
    };

    let (authority, raw_path) = match authority_and_path.find('/') {
        Some(idx) => (&authority_and_path[..idx], &authority_and_path[idx..]),
        None => (authority_and_path, ""),
    };

    let host_part = strip_userinfo(authority);

    if scheme.eq_ignore_ascii_case("file")
        && (host_part.is_empty() || host_part.eq_ignore_ascii_case("localhost"))
    {
        // QUrl::PreferLocalFile: return local filesystem path without "file://".
        let decoded_path = pretty_decode_utf8(raw_path);
        let mut normalized = normalize_path_segments(&decoded_path, true);
        // Strip leading slash before Windows drive letter (e.g. "/C:/Videos/a.mkv" -> "C:/Videos/a.mkv").
        if is_windows_drive_prefixed(&normalized) {
            normalized.remove(0);
        }
        return normalized;
    }

    let decoded_path = pretty_decode_utf8(raw_path);
    let normalized_path = normalize_path_segments(&decoded_path, raw_path.starts_with('/'));

    let mut out = String::with_capacity(mrl.len());
    out.push_str(scheme);
    out.push_str("://");
    out.push_str(&pretty_decode_utf8(host_part));
    out.push_str(&normalized_path);
    if let Some(q) = query {
        out.push_str(&pretty_decode_utf8(q));
    }
    if let Some(f) = fragment {
        out.push_str(&pretty_decode_utf8(f));
    }
    out
}

fn strip_userinfo(authority: &str) -> &str {
    match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => authority,
    }
}

fn is_windows_drive_prefixed(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':'
}

fn normalize_path_segments(path: &str, preserve_leading_slash: bool) -> String {
    if path.is_empty() {
        return String::new();
    }

    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if let Some(&top) = stack.last() {
                if top != ".." && !is_drive_segment(top) {
                    stack.pop();
                    continue;
                }
            }
            if !preserve_leading_slash {
                stack.push("..");
            }
        } else {
            stack.push(seg);
        }
    }

    let mut result = String::new();
    if preserve_leading_slash {
        result.push('/');
    }
    result.push_str(&stack.join("/"));
    if trailing_slash && !result.ends_with('/') {
        result.push('/');
    }
    result
}

fn is_drive_segment(seg: &str) -> bool {
    let b = seg.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn pretty_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let val = (hi << 4) | lo;
                // Keep '%' encoded and avoid decoding ASCII control chars.
                if val != b'%' && !val.is_ascii_control() {
                    decoded.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }

    match String::from_utf8(decoded) {
        Ok(s) => s,
        Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
    }
}

fn hex_val(b: u8) -> Option<u8> {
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

    fn sample_video_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Video,
            files: vec![
                VlcMlFile {
                    mrl: String::from("file:///media/sub.srt"),
                    size: 12_345,
                    file_type: VlcMlFileType::Subtitle,
                    ..Default::default()
                },
                VlcMlFile {
                    mrl: String::from("file:///home/user/Videos/../Videos/My%20Movie.mkv"),
                    size: 4_294_967_296,
                    file_type: VlcMlFileType::Main,
                    present: true,
                    ..Default::default()
                },
            ],
            tracks: vec![
                VlcMlMediaTrack {
                    codec: String::from("h264"),
                    language: String::from("eng"),
                    track_type: VlcMlTrackType::Video,
                    data: VlcMlTrackData::Video {
                        height: 2160,
                        width: 3840,
                        sar_num: 1,
                        sar_den: 1,
                        fps_num: 24,
                        fps_den: 1,
                    },
                    ..Default::default()
                },
                VlcMlMediaTrack {
                    codec: String::from("aac"),
                    language: String::from("eng"),
                    track_type: VlcMlTrackType::Audio,
                    data: VlcMlTrackData::Audio {
                        nb_channels: 6,
                        sample_rate: 48_000,
                    },
                    ..Default::default()
                },
                VlcMlMediaTrack {
                    codec: String::from("subrip"),
                    language: String::from("fra"),
                    description: String::from("French SDH"),
                    track_type: VlcMlTrackType::Subtitle,
                    data: VlcMlTrackData::Subtitle {
                        encoding: String::from("UTF-8"),
                    },
                    ..Default::default()
                },
            ],
            duration_ms: 7_200_000,
            play_count: 0,
            progress: 0.0,
            title: String::from("My Movie"),
            filename: String::from("My Movie.mkv"),
            small_thumbnail: VlcMlThumbnail {
                mrl: String::from("file:///cache/thumb.jpg"),
                status: VlcMlThumbnailStatus::Available,
            },
            ..Default::default()
        }
    }

    #[test]
    fn constructs_mlvideo_and_aggregates_tracks() {
        let media = sample_video_media();
        let mut video = MlVideo::from_media(&media).expect("video media should construct");

        assert!(video.is_new());
        video.set_is_new(false);
        assert!(!video.is_new());

        assert_eq!(video.get_file_size(), 4_294_967_296);
        assert_eq!(video.get_resolution_name(), "4K");
        assert_eq!(video.get_channel(), "5.1");
        assert_eq!(video.get_display_mrl(), "/home/user/Videos/My Movie.mkv");

        assert_eq!(video.get_video_desc().len(), 1);
        assert_eq!(video.get_video_desc()[0].get_codec(), "h264");
        assert_eq!(video.get_video_desc()[0].get_fps(), 24);

        assert_eq!(video.get_audio_desc().len(), 1);
        assert_eq!(video.get_audio_desc()[0].get_nb_channels(), 6);
        assert_eq!(video.get_audio_desc()[0].get_sample_rate(), 48_000);

        assert_eq!(video.get_subtitle_desc().len(), 1);
        assert_eq!(video.get_subtitle_desc()[0].get_description(), "French SDH");
        assert_eq!(video.get_subtitle_desc()[0].get_encoding(), "UTF-8");

        video.set_small_cover(VlcMlThumbnailStatus::Failure, "");
        assert_eq!(video.media.small_cover(), ("", VlcMlThumbnailStatus::Failure));
    }

    #[test]
    fn rejects_non_video_media_type() {
        let mut media = sample_video_media();
        media.media_type = VlcMlMediaType::Audio;
        let err = MlVideo::from_media(&media).expect_err("audio media must be rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn resolution_and_channel_thresholds_match_vlc() {
        assert_eq!(channel_name_from_nb_channels(2), "");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(8), "7.1");

        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(resolution_name_from_size(640, 480), "");
        assert_eq!(resolution_name_from_size(960, 540), "SD");
        assert_eq!(resolution_name_from_size(1920, 1080), "HD");
        assert_eq!(resolution_name_from_size(3840, 2160), "4K");
        assert_eq!(resolution_name_from_size(7680, 4320), "8K");
        // Portrait video uses min/max normalization just like MLHelper.
        assert_eq!(resolution_name_from_size(1080, 1920), "HD");
    }

    #[test]
    fn display_mrl_strips_userinfo_normalizes_and_handles_local_files() {
        assert_eq!(
            format_display_mrl("https://alice:secret@example.com/a/b/../c%20d.mp4"),
            "https://example.com/a/c d.mp4"
        );
        assert_eq!(
            format_display_mrl("file:///C:/Videos/./clip%201.mkv"),
            "C:/Videos/clip 1.mkv"
        );
        assert_eq!(
            format_display_mrl("file://localhost/tmp/dir/../test.mp4"),
            "/tmp/test.mp4"
        );
    }

    #[test]
    fn is_new_false_when_played_or_in_progress() {
        let mut played = sample_video_media();
        played.play_count = 1;
        let v_played = MlVideo::from_media(&played).unwrap();
        assert!(!v_played.is_new());

        let mut in_progress = sample_video_media();
        in_progress.progress = 0.25;
        let v_prog = MlVideo::from_media(&in_progress).unwrap();
        assert!(!v_prog.is_new());
        assert_eq!(
            v_prog.media.progress_ticks(),
            vlc_tick_from_ms(7_200_000) / 4
        );
    }
}
