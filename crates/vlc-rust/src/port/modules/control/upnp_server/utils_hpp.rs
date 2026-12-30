//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/utils.hpp`.
//!
//! Copyright © 2021 VLC authors and VideoLAN
//! Authors: Alaric Senat <alaric@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::fmt;
use std::net::{IpAddr, SocketAddr};

use crate::prelude::*;

/// Media type classification mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Elementary track type classification mirroring `vlc_ml_track_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Media file role classification mirroring `vlc_ml_file_type_t`.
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

/// Thumbnail slot size mirroring `vlc_ml_thumbnail_size_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Total number of thumbnail slots per media/album (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Thumbnail generation status mirroring `vlc_ml_thumbnail_status_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Media library thumbnail descriptor mirroring `vlc_ml_thumbnail_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Media library file entry mirroring `vlc_ml_file_t`.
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

/// Media library elementary track entry mirroring `vlc_ml_media_track_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
}

/// Media library media item mirroring `vlc_ml_media_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub duration_ms: i64,
    pub title: String,
    pub filename: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

/// Media library album descriptor mirroring `vlc_ml_album_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

/// Borrowed reference alias mirroring `template <typename T> using ConstRef = std::reference_wrapper<const T>`.
pub type ConstRef<'a, T> = &'a T;

/// Borrowed reference to a media track (`using MediaTrackRef = ConstRef<vlc_ml_media_track_t>`).
pub type MediaTrackRef<'a> = ConstRef<'a, VlcMlMediaTrack>;

/// Borrowed reference to a media file (`using MediaFileRef = ConstRef<vlc_ml_file_t>`).
pub type MediaFileRef<'a> = ConstRef<'a, VlcMlFile>;

/// Single HTTP response header entry stored in [`UpnpListHead`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpExtraHeader {
    pub name: String,
    pub value: String,
}

impl UpnpExtraHeader {
    /// Formats this header as `"Name: Value"`.
    pub fn formatted(&self) -> String {
        format!("{}: {}", self.name, self.value)
    }
}

/// Pure-Rust representation of libupnp's `UpnpListHead` for response headers.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UpnpListHead {
    pub headers: Vec<UpnpExtraHeader>,
}

impl UpnpListHead {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a header by case-insensitive name lookup.
    pub fn find(&self, name: &str) -> Option<&UpnpExtraHeader> {
        self.headers
            .iter()
            .find(|hdr| hdr.name.eq_ignore_ascii_case(name))
    }

    /// Finds a mutable header by case-insensitive name lookup.
    pub fn find_mut(&mut self, name: &str) -> Option<&mut UpnpExtraHeader> {
        self.headers
            .iter_mut()
            .find(|hdr| hdr.name.eq_ignore_ascii_case(name))
    }
}

/// Split MIME type (`media_type/file_type`) mirroring `utils::MimeType`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct MimeType {
    pub media_type: String,
    pub file_type: String,
}

impl MimeType {
    pub fn new(media_type: impl Into<String>, file_type: impl Into<String>) -> Self {
        Self {
            media_type: media_type.into(),
            file_type: file_type.into(),
        }
    }

    /// Joins `media_type` and `file_type` with `'/'`.
    pub fn combine(&self) -> String {
        format!("{}/{}", self.media_type, self.file_type)
    }
}

impl fmt::Display for MimeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.media_type, self.file_type)
    }
}

/// Maps a media library media type and file extension into a [`MimeType`].
///
/// Mirrors `utils::get_mimetype(vlc_ml_media_type_t, const std::string&)`:
/// `"ts"` and `"mp3"` map to subtype `"mpeg"` for broad DLNA/UPnP player compatibility.
pub fn get_mimetype(media_type: VlcMlMediaType, file_extension: &str) -> MimeType {
    let mime_end = match file_extension {
        "ts" | "mp3" => "mpeg",
        other => other,
    };
    let prefix = match media_type {
        VlcMlMediaType::Audio => "audio",
        VlcMlMediaType::Unknown | VlcMlMediaType::Video => "video",
    };
    MimeType::new(prefix, mime_end)
}

/// Extracts the substring after the last `'.'` in `file`, or an empty string if none exists.
pub fn file_extension(file: &str) -> String {
    match file.rfind('.') {
        Some(pos) => file[pos + 1..].to_string(),
        None => String::new(),
    }
}

/// Formats a UPnP server base URL from an IP/host string and port (`"http://<addr>:<port>/"`).
pub fn format_server_url(addr: &str, port: u16) -> String {
    format!("http://{addr}:{port}/")
}

/// Returns the UPnP server base URL configured via `VLC_UPNP_SERVER_URL` or the default loopback URL.
pub fn get_server_url() -> String {
    std::env::var("VLC_UPNP_SERVER_URL").unwrap_or_else(|_| format_server_url("127.0.0.1", 0))
}

/// Builds the UPnP server root asset directory from a system data directory (`"<sys_data_dir>/upnp_server/"`).
pub fn format_root_dir(sys_data_dir: &str) -> String {
    let trimmed = sys_data_dir.trim_end_matches(['/', '\\']);
    format!("{trimmed}/upnp_server/")
}

/// Returns the UPnP server static asset root directory (`VLC_PKG_DATA_DIR/upnp_server/`).
pub fn get_root_dir() -> String {
    let base = std::env::var("VLC_PKG_DATA_DIR").unwrap_or_else(|_| "/usr/share/vlc".to_string());
    format_root_dir(&base)
}

/// Converts a socket address's IP component to its canonical string form (`inet_ntop` behavior).
pub fn addr_to_string(addr: &SocketAddr) -> String {
    ip_to_string(addr.ip())
}

/// Converts an IPv4 or IPv6 address to its string representation.
pub fn ip_to_string(ip: IpAddr) -> String {
    ip.to_string()
}

/// Filters `media.tracks` by `track_type`, returning borrowed references.
pub fn get_media_tracks<'a>(
    media: &'a VlcMlMedia,
    track_type: VlcMlTrackType,
) -> Vec<MediaTrackRef<'a>> {
    media
        .tracks
        .iter()
        .filter(|track| track.track_type == track_type)
        .collect()
}

/// Filters `media.files` by `file_type`, returning borrowed references.
pub fn get_media_files<'a>(
    media: &'a VlcMlMedia,
    file_type: VlcMlFileType,
) -> Vec<MediaFileRef<'a>> {
    media
        .files
        .iter()
        .filter(|file| file.file_type == file_type)
        .collect()
}

/// Builds the album small-thumbnail HTTP URL relative to `server_url`, or `""` if unavailable.
pub fn album_thumbnail_url_with_base(album: &VlcMlAlbum, server_url: &str) -> String {
    let thumbnail = &album.thumbnails[VlcMlThumbnailSize::Small as usize];
    if thumbnail.status != VlcMlThumbnailStatus::Available {
        return String::new();
    }
    let ext = file_extension(&thumbnail.mrl);
    format!("{server_url}thumbnail/small/album/{}.{ext}", album.id)
}

/// Builds the album small-thumbnail HTTP URL using [`get_server_url`].
pub fn album_thumbnail_url(album: &VlcMlAlbum) -> String {
    album_thumbnail_url_with_base(album, &get_server_url())
}

/// Builds the media thumbnail HTTP URL relative to `server_url` for the given `size`.
pub fn thumbnail_url_with_base(
    media: &VlcMlMedia,
    size: VlcMlThumbnailSize,
    server_url: &str,
) -> String {
    let size_label = match size {
        VlcMlThumbnailSize::Small => "small",
        VlcMlThumbnailSize::Banner => "banner",
    };
    let thumbnail = &media.thumbnails[size as usize];
    let ext = file_extension(&thumbnail.mrl);
    format!("{server_url}thumbnail/{size_label}/media/{}.{ext}", media.id)
}

/// Builds the media thumbnail HTTP URL using [`get_server_url`].
pub fn thumbnail_url(media: &VlcMlMedia, size: VlcMlThumbnailSize) -> String {
    thumbnail_url_with_base(media, size, &get_server_url())
}

/// HTTP and DLNA protocol helpers mirroring `namespace utils::http`.
pub mod http {
    use super::{MimeType, UpnpExtraHeader, UpnpListHead};

    const DLNA_ORG_CONVERSION_NONE: u32 = 0;
    const DLNA_ORG_OPERATION_RANGE: u32 = 0x01;
    const DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE: u32 = 1 << 24;
    const DLNA_ORG_FLAG_BACKGROUND_TRANSFER_MODE: u32 = 1 << 22;
    const DLNA_ORG_FLAG_CONNECTION_STALL: u32 = 1 << 21;
    const DLNA_ORG_FLAG_DLNA_V15: u32 = 1 << 20;

    /// Inserts or updates an HTTP response header in `list` (`utils::http::add_response_hdr`).
    pub fn add_response_hdr(list: &mut UpnpListHead, resp: (&str, &str)) {
        let (name, value) = resp;
        if let Some(existing) = list.find_mut(name) {
            existing.value = value.to_string();
        } else {
            list.headers.push(UpnpExtraHeader {
                name: name.to_string(),
                value: value.to_string(),
            });
        }
    }

    /// Formats the DLNA `protocolInfo` fourth-field string for `dlna_profile`
    /// (`utils::http::get_dlna_extra_protocol_info`).
    pub fn get_dlna_extra_protocol_info(dlna_profile: &MimeType) -> String {
        let profile_name = match dlna_profile.media_type.as_str() {
            "audio" => "AAC_ISO_320",
            "image" => "JPEG_MED",
            _ => "AVC_MP4_MP_SD",
        };
        let mime = dlna_profile.combine();
        let flags = DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE
            | DLNA_ORG_FLAG_BACKGROUND_TRANSFER_MODE
            | DLNA_ORG_FLAG_CONNECTION_STALL
            | DLNA_ORG_FLAG_DLNA_V15;

        format!(
            "http-get:*:{mime}:DLNA.ORG_PN={profile_name};DLNA.ORG_OP={:02x};DLNA.ORG_CI={};DLNA.ORG_FLAGS={flags:08x}{:024x}",
            DLNA_ORG_OPERATION_RANGE,
            DLNA_ORG_CONVERSION_NONE,
            0u32
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};

    #[test]
    fn mimetype_and_extension_mapping() {
        assert_eq!(file_extension("movie.mkv"), "mkv");
        assert_eq!(file_extension("archive.tar.gz"), "gz");
        assert_eq!(file_extension("README"), "");

        let ts_video = get_mimetype(VlcMlMediaType::Video, "ts");
        assert_eq!(ts_video.combine(), "video/mpeg");

        let mp3_audio = get_mimetype(VlcMlMediaType::Audio, "mp3");
        assert_eq!(mp3_audio.combine(), "audio/mpeg");

        let unknown_mkv = get_mimetype(VlcMlMediaType::Unknown, "mkv");
        assert_eq!(unknown_mkv.to_string(), "video/mkv");
    }

    #[test]
    fn address_and_server_formatting() {
        let v4 = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 168, 1, 42), 8080));
        assert_eq!(addr_to_string(&v4), "192.168.1.42");

        let v6 = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 8080, 0, 0));
        assert_eq!(addr_to_string(&v6), "::1");

        assert_eq!(
            format_server_url("192.168.1.42", 49152),
            "http://192.168.1.42:49152/"
        );
        assert_eq!(
            format_root_dir("/usr/share/vlc/"),
            "/usr/share/vlc/upnp_server/"
        );
    }

    #[test]
    fn media_filters_and_thumbnail_urls() {
        let media = VlcMlMedia {
            id: 77,
            media_type: VlcMlMediaType::Video,
            files: vec![
                VlcMlFile {
                    mrl: "file:///media/film.mp4".into(),
                    file_type: VlcMlFileType::Main,
                    present: true,
                    ..Default::default()
                },
                VlcMlFile {
                    mrl: "file:///media/film.srt".into(),
                    file_type: VlcMlFileType::Subtitle,
                    present: true,
                    ..Default::default()
                },
            ],
            tracks: vec![
                VlcMlMediaTrack {
                    codec: "h264".into(),
                    track_type: VlcMlTrackType::Video,
                    ..Default::default()
                },
                VlcMlMediaTrack {
                    codec: "aac".into(),
                    track_type: VlcMlTrackType::Audio,
                    ..Default::default()
                },
            ],
            thumbnails: [
                VlcMlThumbnail {
                    mrl: "file:///cache/small_77.jpg".into(),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    mrl: "file:///cache/banner_77.png".into(),
                    status: VlcMlThumbnailStatus::Available,
                },
            ],
            ..Default::default()
        };

        assert_eq!(get_media_tracks(&media, VlcMlTrackType::Audio).len(), 1);
        assert_eq!(get_media_files(&media, VlcMlFileType::Main).len(), 1);
        assert_eq!(
            thumbnail_url_with_base(&media, VlcMlThumbnailSize::Small, "http://10.0.0.5:8080/"),
            "http://10.0.0.5:8080/thumbnail/small/media/77.jpg"
        );
        assert_eq!(
            thumbnail_url_with_base(&media, VlcMlThumbnailSize::Banner, "http://10.0.0.5:8080/"),
            "http://10.0.0.5:8080/thumbnail/banner/media/77.png"
        );

        let missing_album = VlcMlAlbum {
            id: 12,
            ..Default::default()
        };
        assert_eq!(
            album_thumbnail_url_with_base(&missing_album, "http://10.0.0.5:8080/"),
            ""
        );

        let ready_album = VlcMlAlbum {
            id: 12,
            thumbnails: [
                VlcMlThumbnail {
                    mrl: "file:///cache/alb_12.webp".into(),
                    status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail::default(),
            ],
            ..Default::default()
        };
        assert_eq!(
            album_thumbnail_url_with_base(&ready_album, "http://10.0.0.5:8080/"),
            "http://10.0.0.5:8080/thumbnail/small/album/12.webp"
        );
    }

    #[test]
    fn http_headers_and_dlna_protocol_info() {
        let mut hdrs = UpnpListHead::new();
        http::add_response_hdr(&mut hdrs, ("Content-Type", "video/mp4"));
        http::add_response_hdr(&mut hdrs, ("content-type", "video/mpeg"));
        assert_eq!(hdrs.headers.len(), 1);
        assert_eq!(hdrs.headers[0].formatted(), "Content-Type: video/mpeg");

        let audio_info = http::get_dlna_extra_protocol_info(&MimeType::new("audio", "mpeg"));
        assert_eq!(
            audio_info,
            "http-get:*:audio/mpeg:DLNA.ORG_PN=AAC_ISO_320;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );

        let video_info = http::get_dlna_extra_protocol_info(&MimeType::new("video", "mp4"));
        assert_eq!(
            video_info,
            "http-get:*:video/mp4:DLNA.ORG_PN=AVC_MP4_MP_SD;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );
    }
}
