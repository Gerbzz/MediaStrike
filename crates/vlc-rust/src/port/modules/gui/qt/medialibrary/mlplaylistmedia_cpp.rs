//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlplaylistmedia.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/qt/medialibrary/mlplaylistmedia.cpp` (with interface
//!   definitions from `mlplaylistmedia.hpp`, `mlmedia.hpp`, `mlvideo.hpp`, and `mlhelper.cpp`)
//! - Upstream copyright: Copyright (C) 2021 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Thumbnail generation/availability status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail descriptor (`MLMedia::MLThumbnail`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: MlThumbnailStatus,
}

impl MlThumbnail {
    pub fn new(mrl: impl Into<String>, status: MlThumbnailStatus) -> Self {
        Self {
            mrl: mrl.into(),
            status,
        }
    }
}

/// Media library item classification (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// File role inside a media entry (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlFileType {
    #[default]
    Unknown,
    Main,
    Part,
    Soundtrack,
    Subtitle,
    Playlist,
}

/// File metadata attached to a media entry (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification_date: i64,
    pub file_type: MlFileType,
    pub external: bool,
    pub removable: bool,
    pub present: bool,
}

/// Video-specific track parameters (`vlc_ml_media_track_t::v`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlMediaTrackVideo {
    pub height: u32,
    pub width: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub fps_num: u32,
    pub fps_den: u32,
}

/// Audio-specific track parameters (`vlc_ml_media_track_t::a`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MlMediaTrackAudio {
    pub nb_channels: u32,
    pub sample_rate: u32,
}

/// Subtitle-specific track parameters (`vlc_ml_media_track_t::s`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaTrackSubtitle {
    pub encoding: String,
}

/// Typed elementary stream track payload (`vlc_ml_track_type_t` + union).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MlMediaTrackKind {
    Unknown,
    Video(MlMediaTrackVideo),
    Audio(MlMediaTrackAudio),
    Subtitle(MlMediaTrackSubtitle),
}

impl Default for MlMediaTrackKind {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Media track metadata (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub bitrate: u32,
    pub kind: MlMediaTrackKind,
}

/// Input media record mirroring `vlc_ml_media_t` for constructing [`MLPlaylistMedia`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MlMediaInput {
    pub id: i64,
    pub media_type: MlMediaType,
    pub title: String,
    pub filename: String,
    pub duration_ms: i64,
    pub progress: f64,
    pub play_count: u32,
    pub last_played_date: i64,
    pub is_favorite: bool,
    pub small_thumbnail: MlThumbnail,
    pub banner_thumbnail: MlThumbnail,
    pub files: Vec<MlMediaFile>,
    pub tracks: Vec<MlMediaTrack>,
}

/// Video stream summary exposed to playlist media consumers (`VideoDescription`).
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

    pub fn codec(&self) -> &str {
        &self.codec
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }
}

/// Audio stream summary exposed to playlist media consumers (`AudioDescription`).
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

    pub fn codec(&self) -> &str {
        &self.codec
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn nb_channels(&self) -> u32 {
        self.nb_channels
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

/// Maps maximum audio channel count to VLC's human-readable surround label
/// (`channelNameFromNbChannels` in `mlhelper.cpp`).
pub fn channel_name_from_nb_channels(nb_channels: u32) -> String {
    if nb_channels >= 8 {
        "7.1".to_string()
    } else if nb_channels >= 6 {
        "5.1".to_string()
    } else {
        String::new()
    }
}

/// Maps maximum video dimensions to VLC's resolution badge
/// (`resolutionNameFromSize` in `mlhelper.cpp`).
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> String {
    if max_width == 0 || max_height == 0 {
        return String::new();
    }

    let real_height = max_height.min(max_width);
    let real_width = max_width.max(max_height) as f64;

    if real_height >= 4320 || real_width >= 4320.0 * (16.0 / 9.0) {
        "8K".to_string()
    } else if real_height >= 2160 || real_width >= 2160.0 * (16.0 / 9.0) {
        "4K".to_string()
    } else if real_height >= 1080 || real_width >= 1080.0 * (16.0 / 9.0) {
        "HD".to_string()
    } else if real_height >= 540 || real_width >= 540.0 * (16.0 / 9.0) {
        "SD".to_string()
    } else {
        String::new()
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

fn flush_pending_percent_bytes(
    pending: &mut Vec<u8>,
    pending_raw: &mut Vec<&str>,
    out: &mut String,
) {
    if pending.is_empty() {
        return;
    }
    if let Ok(decoded) = std::str::from_utf8(pending) {
        for ch in decoded.chars() {
            if ch.is_control() {
                let mut buf = [0u8; 4];
                for &b in ch.encode_utf8(&mut buf).as_bytes() {
                    out.push('%');
                    out.push(char::from(b"0123456789ABCDEF"[(b >> 4) as usize]));
                    out.push(char::from(b"0123456789ABCDEF"[(b & 0x0F) as usize]));
                }
            } else {
                out.push(ch);
            }
        }
    } else {
        for raw in pending_raw.iter() {
            out.push_str(raw);
        }
    }
    pending.clear();
    pending_raw.clear();
}

fn pretty_percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut pending = Vec::<u8>::new();
    let mut pending_raw = Vec::<&str>::new();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                let val = (hi << 4) | lo;
                if val < 0x20 || val == 0x7F {
                    flush_pending_percent_bytes(&mut pending, &mut pending_raw, &mut out);
                    out.push_str(&input[i..i + 3]);
                } else {
                    pending.push(val);
                    pending_raw.push(&input[i..i + 3]);
                }
                i += 3;
                continue;
            }
        }
        flush_pending_percent_bytes(&mut pending, &mut pending_raw, &mut out);
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    flush_pending_percent_bytes(&mut pending, &mut pending_raw, &mut out);
    out
}

fn normalize_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.len() > 1 && path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(&last) = stack.last() {
                    if last != ".." {
                        stack.pop();
                    } else if !leading_slash {
                        stack.push("..");
                    }
                } else if !leading_slash {
                    stack.push("..");
                }
            }
            _ => stack.push(seg),
        }
    }

    let mut result = String::new();
    if leading_slash {
        result.push('/');
    }
    result.push_str(&stack.join("/"));
    if trailing_slash && !result.ends_with('/') {
        result.push('/');
    }
    result
}

/// Formats an MRL for UI display, matching:
/// `m_mrl.toString(QUrl::PrettyDecoded | QUrl::RemoveUserInfo | QUrl::PreferLocalFile | QUrl::NormalizePathSegments)`.
pub fn format_mrl_display(raw_mrl: &str) -> String {
    if raw_mrl.is_empty() {
        return String::new();
    }

    // Separate fragment and query before scheme/authority/path handling.
    let (without_frag, frag) = match raw_mrl.find('#') {
        Some(idx) => (&raw_mrl[..idx], Some(&raw_mrl[idx..])),
        None => (raw_mrl, None),
    };
    let (base, query) = match without_frag.find('?') {
        Some(idx) => (&without_frag[..idx], Some(&without_frag[idx..])),
        None => (without_frag, None),
    };

    let (scheme, rest) = match base.find("://") {
        Some(idx) if !base[..idx].is_empty() && !base[..idx].contains('/') => {
            (Some(&base[..idx]), &base[idx + 3..])
        }
        _ => (None, base),
    };

    let mut out = String::new();
    if let Some(scheme) = scheme {
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };

        // QUrl::RemoveUserInfo: strip `user[:password]@` from authority.
        let host_port = match authority.rfind('@') {
            Some(idx) => &authority[idx + 1..],
            None => authority,
        };

        let norm_path = normalize_path_segments(path);
        let decoded_path = pretty_percent_decode(&norm_path);

        // QUrl::PreferLocalFile: convert `file:///...` or `file://localhost/...` to a local path.
        let is_local_file = scheme.eq_ignore_ascii_case("file")
            && (host_port.is_empty() || host_port.eq_ignore_ascii_case("localhost"));

        if is_local_file && query.is_none() && frag.is_none() {
            let bytes = decoded_path.as_bytes();
            if bytes.len() >= 4
                && bytes[0] == b'/'
                && bytes[1].is_ascii_alphabetic()
                && bytes[2] == b':'
                && bytes[3] == b'/'
            {
                return decoded_path[1..].to_string();
            }
            return decoded_path;
        }

        out.push_str(scheme);
        out.push_str("://");
        out.push_str(&pretty_percent_decode(host_port));
        out.push_str(&decoded_path);
    } else {
        out.push_str(&pretty_percent_decode(&normalize_path_segments(rest)));
    }

    if let Some(q) = query {
        out.push_str(&pretty_percent_decode(q));
    }
    if let Some(f) = frag {
        out.push_str(&pretty_percent_decode(f));
    }
    out
}

/// Playlist item representation porting `MLPlaylistMedia` (`mlplaylistmedia.hpp` / `mlplaylistmedia.cpp`)
/// together with its inherited `MLMedia` properties.
#[derive(Debug, Clone, PartialEq)]
pub struct MLPlaylistMedia {
    id: i64,
    title: String,
    file_name: String,
    small_thumbnail: MlThumbnail,
    banner_thumbnail: MlThumbnail,
    duration_ms: i64,
    duration: VlcTick,
    progress: f64,
    play_count: u32,
    mrl: String,
    media_type: MlMediaType,
    is_favorite: bool,
    last_played_date: i64,
    resolution: String,
    channel: String,
    video: Vec<VideoDescription>,
    audio: Vec<AudioDescription>,
}

impl MLPlaylistMedia {
    /// Constructs an [`MLPlaylistMedia`] from a media library record (`MLPlaylistMedia::MLPlaylistMedia`).
    pub fn new(data: &MlMediaInput) -> Self {
        let extract_thumbnail = |thumb: &MlThumbnail| -> MlThumbnail {
            let mrl = if thumb.status == MlThumbnailStatus::Available {
                thumb.mrl.clone()
            } else {
                String::new()
            };
            MlThumbnail {
                mrl,
                status: thumb.status,
            }
        };

        let mrl = data
            .files
            .iter()
            .find(|f| f.file_type == MlFileType::Main)
            .map(|f| f.mrl.clone())
            .unwrap_or_default();

        let mut width: u32 = 0;
        let mut height: u32 = 0;
        let mut nb_channels: u32 = 0;
        let mut video = Vec::new();
        let mut audio = Vec::new();

        for track in &data.tracks {
            match &track.kind {
                MlMediaTrackKind::Video(v) => {
                    width = width.max(v.width);
                    height = height.max(v.height);
                    video.push(VideoDescription::new(
                        track.codec.clone(),
                        track.language.clone(),
                        v.fps_num,
                    ));
                }
                MlMediaTrackKind::Audio(a) => {
                    nb_channels = nb_channels.max(a.nb_channels);
                    audio.push(AudioDescription::new(
                        track.codec.clone(),
                        track.language.clone(),
                        a.nb_channels,
                        a.sample_rate,
                    ));
                }
                MlMediaTrackKind::Unknown | MlMediaTrackKind::Subtitle(_) => {}
            }
        }

        let channel = channel_name_from_nb_channels(nb_channels);
        let resolution = resolution_name_from_size(width, height);
        let duration = if data.duration_ms > 0 {
            vlc_tick_from_ms(data.duration_ms)
        } else {
            VLC_TICK_INVALID
        };

        Self {
            id: data.id,
            title: data.title.clone(),
            file_name: data.filename.clone(),
            small_thumbnail: extract_thumbnail(&data.small_thumbnail),
            banner_thumbnail: extract_thumbnail(&data.banner_thumbnail),
            duration_ms: data.duration_ms,
            duration,
            progress: data.progress,
            play_count: data.play_count,
            mrl,
            media_type: data.media_type,
            is_favorite: data.is_favorite,
            last_played_date: data.last_played_date,
            resolution,
            channel,
            video,
            audio,
        }
    }

    /// Returns `true` when the item has a single play count and non-positive progress
    /// (`MLPlaylistMedia::isNew`).
    pub fn is_new(&self) -> bool {
        self.play_count == 1 && self.progress <= 0.0
    }

    /// Updates the small cover thumbnail and status (`MLPlaylistMedia::setSmallCover`).
    pub fn set_small_cover(&mut self, thumbnail: impl Into<String>, status: MlThumbnailStatus) {
        self.small_thumbnail = MlThumbnail::new(thumbnail, status);
    }

    /// Returns the small cover MRL and status (`MLMedia::smallCover`).
    pub fn small_cover(&self) -> (&str, MlThumbnailStatus) {
        (&self.small_thumbnail.mrl, self.small_thumbnail.status)
    }

    /// Returns the banner cover MRL and status (`MLMedia::bannerCover`).
    pub fn banner_cover(&self) -> (&str, MlThumbnailStatus) {
        (&self.banner_thumbnail.mrl, self.banner_thumbnail.status)
    }

    /// Returns the computed resolution label such as `"SD"`, `"HD"`, `"4K"`, or `"8K"`
    /// (`MLPlaylistMedia::getResolutionName`).
    pub fn get_resolution_name(&self) -> &str {
        &self.resolution
    }

    /// Returns the computed audio channel label such as `"5.1"` or `"7.1"`
    /// (`MLPlaylistMedia::getChannel`).
    pub fn get_channel(&self) -> &str {
        &self.channel
    }

    /// Returns the normalized, userinfo-free, pretty-decoded display MRL
    /// (`MLPlaylistMedia::getMRLDisplay`).
    pub fn get_mrl_display(&self) -> String {
        format_mrl_display(&self.mrl)
    }

    /// Returns the video track descriptions (`MLPlaylistMedia::getVideo`).
    pub fn get_video(&self) -> &[VideoDescription] {
        &self.video
    }

    /// Returns the audio track descriptions (`MLPlaylistMedia::getAudio`).
    pub fn get_audio(&self) -> &[AudioDescription] {
        &self.audio
    }

    pub fn id(&self) -> i64 {
        self.id
    }

    pub fn valid(&self) -> bool {
        self.id != 0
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

    pub fn duration_tick(&self) -> VlcTick {
        self.duration
    }

    pub fn progress(&self) -> f64 {
        self.progress
    }

    pub fn progress_tick(&self) -> VlcTick {
        if self.duration == VLC_TICK_INVALID || self.progress <= 0.0 {
            VLC_TICK_INVALID
        } else {
            (self.duration as f64 * self.progress).round() as VlcTick
        }
    }

    pub fn play_count(&self) -> u32 {
        self.play_count
    }

    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    pub fn media_type(&self) -> MlMediaType {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_media_input() -> MlMediaInput {
        MlMediaInput {
            id: 42,
            media_type: MlMediaType::Video,
            title: "Sample Film".to_string(),
            filename: "sample_film.mkv".to_string(),
            duration_ms: 90_000,
            progress: 0.0,
            play_count: 1,
            last_played_date: 1_700_000_000,
            is_favorite: false,
            small_thumbnail: MlThumbnail::new("file:///tmp/small.jpg", MlThumbnailStatus::Missing),
            banner_thumbnail: MlThumbnail::new(
                "file:///tmp/banner.jpg",
                MlThumbnailStatus::Available,
            ),
            files: vec![
                MlMediaFile {
                    mrl: "file:///tmp/extra.srt".to_string(),
                    file_type: MlFileType::Subtitle,
                    ..Default::default()
                },
                MlMediaFile {
                    mrl: "file:///home/user/Videos/./2024/../Sample%20Film.mkv".to_string(),
                    file_type: MlFileType::Main,
                    present: true,
                    ..Default::default()
                },
            ],
            tracks: vec![
                MlMediaTrack {
                    codec: "h264".to_string(),
                    language: "eng".to_string(),
                    kind: MlMediaTrackKind::Video(MlMediaTrackVideo {
                        width: 1280,
                        height: 720,
                        fps_num: 24,
                        fps_den: 1,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                MlMediaTrack {
                    codec: "hevc".to_string(),
                    language: "eng".to_string(),
                    kind: MlMediaTrackKind::Video(MlMediaTrackVideo {
                        width: 3840,
                        height: 2160,
                        fps_num: 60,
                        fps_den: 1,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                MlMediaTrack {
                    codec: "aac".to_string(),
                    language: "eng".to_string(),
                    kind: MlMediaTrackKind::Audio(MlMediaTrackAudio {
                        nb_channels: 2,
                        sample_rate: 48_000,
                    }),
                    ..Default::default()
                },
                MlMediaTrack {
                    codec: "eac3".to_string(),
                    language: "fra".to_string(),
                    kind: MlMediaTrackKind::Audio(MlMediaTrackAudio {
                        nb_channels: 6,
                        sample_rate: 48_000,
                    }),
                    ..Default::default()
                },
            ],
        }
    }

    #[test]
    fn constructs_track_descriptions_and_max_labels() {
        let item = MLPlaylistMedia::new(&sample_media_input());

        assert_eq!(item.get_resolution_name(), "4K");
        assert_eq!(item.get_channel(), "5.1");
        assert_eq!(item.get_video().len(), 2);
        assert_eq!(item.get_video()[0].codec(), "h264");
        assert_eq!(item.get_video()[1].fps(), 60);
        assert_eq!(item.get_audio().len(), 2);
        assert_eq!(item.get_audio()[1].language(), "fra");
        assert_eq!(item.get_audio()[1].nb_channels(), 6);
        assert_eq!(item.get_audio()[1].sample_rate(), 48_000);
        assert_eq!(item.duration_tick(), vlc_tick_from_ms(90_000));
        // Missing thumbnail status clears MRL in MLMedia constructor, Available preserves it.
        assert_eq!(item.small_cover(), ("", MlThumbnailStatus::Missing));
        assert_eq!(
            item.banner_cover(),
            ("file:///tmp/banner.jpg", MlThumbnailStatus::Available)
        );
    }

    #[test]
    fn is_new_and_set_small_cover() {
        let mut input = sample_media_input();
        let mut item = MLPlaylistMedia::new(&input);
        assert!(item.is_new());

        item.set_small_cover("file:///tmp/new_cover.png", MlThumbnailStatus::Available);
        assert_eq!(
            item.small_cover(),
            ("file:///tmp/new_cover.png", MlThumbnailStatus::Available)
        );

        input.progress = 0.25;
        let item_in_progress = MLPlaylistMedia::new(&input);
        assert!(!item_in_progress.is_new());

        input.progress = 0.0;
        input.play_count = 2;
        let item_replayed = MLPlaylistMedia::new(&input);
        assert!(!item_replayed.is_new());
    }

    #[test]
    fn mrl_display_removes_userinfo_normalizes_and_prefers_local_file() {
        let item = MLPlaylistMedia::new(&sample_media_input());
        assert_eq!(item.get_mrl_display(), "/home/user/Videos/Sample Film.mkv");

        assert_eq!(
            format_mrl_display("https://alice:secret@media.example.org/a/b/../My%20Video.mp4?t=10"),
            "https://media.example.org/a/My Video.mp4?t=10"
        );
        assert_eq!(
            format_mrl_display("file:///C:/Users/Demo/./clip%20name.mkv"),
            "C:/Users/Demo/clip name.mkv"
        );
    }

    #[test]
    fn channel_and_resolution_edge_cases() {
        assert_eq!(channel_name_from_nb_channels(8), "7.1");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(2), "");

        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(resolution_name_from_size(7680, 4320), "8K");
        assert_eq!(resolution_name_from_size(1920, 1080), "HD");
        assert_eq!(resolution_name_from_size(720, 540), "SD");
        assert_eq!(resolution_name_from_size(320, 240), "");
    }
}
