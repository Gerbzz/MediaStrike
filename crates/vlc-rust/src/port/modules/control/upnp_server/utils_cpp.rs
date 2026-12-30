//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/utils.cpp` (and `utils.hpp`).
//!
//! Copyright © 2021-2024 VLC authors and VideoLAN
//! Original author: Alaric Senat <alaric@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;
use std::net::{IpAddr, SocketAddr};

use crate::prelude::{VlcError, VlcFourcc, VlcResult};

/// Subdirectory appended to `VLC_PKG_DATA_DIR` by `get_root_dir`.
pub const UPNP_SERVER_SUBDIR: &str = "/upnp_server/";

/// DLNA transport protocol (`dlna_transport_protocol_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaTransportProtocol {
    Unknown,
    #[default]
    Http,
    Rtp,
    Any,
}

/// DLNA conversion indicator (`dlna_org_conversion_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaOrgConversion {
    #[default]
    None = 0,
    Transcoded = 1,
}

/// DLNA operations parameter (`dlna_org_operation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaOrgOperation {
    #[default]
    None = 0x00,
    Range = 0x01,
    TimeSeek = 0x10,
}

/// DLNA media class (`dlna_media_class_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaMediaClass {
    #[default]
    Unknown,
    Image,
    Audio,
    Av,
    Collection,
}

/// DLNA.ORG_FLAGS bitmask constants (`dlna_org_flags_t`).
pub mod dlna_org_flags {
    pub const SENDER_PACED: u32 = 1 << 31;
    pub const TIME_BASED_SEEK: u32 = 1 << 30;
    pub const BYTE_BASED_SEEK: u32 = 1 << 29;
    pub const PLAY_CONTAINER: u32 = 1 << 28;
    pub const S0_INCREASE: u32 = 1 << 27;
    pub const SN_INCREASE: u32 = 1 << 26;
    pub const RTSP_PAUSE: u32 = 1 << 25;
    pub const STREAMING_TRANSFER_MODE: u32 = 1 << 24;
    pub const INTERACTIVE_TRANSFER_MODE: u32 = 1 << 23;
    pub const BACKGROUND_TRANSFER_MODE: u32 = 1 << 22;
    pub const CONNECTION_STALL: u32 = 1 << 21;
    pub const DLNA_V15: u32 = 1 << 20;
}

/// DLNA profile descriptor (`dlna_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DlnaProfile {
    pub name: String,
    pub mux: String,
    pub mime: String,
    pub media: DlnaMediaClass,
    pub video_codec: VlcFourcc,
    pub audio_codec: VlcFourcc,
}

impl DlnaProfile {
    pub fn default_audio() -> Self {
        Self {
            name: String::from("AAC_ISO_320"),
            mux: String::from("mp4stream"),
            mime: String::from("audio/mp4"),
            media: DlnaMediaClass::Audio,
            video_codec: VlcFourcc(0),
            audio_codec: VlcFourcc::from_bytes(*b"mp4a"),
        }
    }

    pub fn default_video() -> Self {
        Self {
            name: String::from("AVC_MP4_MP_SD"),
            mux: String::from("mp4stream"),
            mime: String::from("video/mp4"),
            media: DlnaMediaClass::Av,
            video_codec: VlcFourcc::from_bytes(*b"h264"),
            audio_codec: VlcFourcc::from_bytes(*b"mp4a"),
        }
    }

    pub fn default_image() -> Self {
        Self {
            name: String::from("JPEG_MED"),
            mux: String::from("jpg"),
            mime: String::from("image/jpeg"),
            media: DlnaMediaClass::Image,
            video_codec: VlcFourcc::from_bytes(*b"jpeg"),
            audio_codec: VlcFourcc(0),
        }
    }
}

/// DLNA protocol info tuple (`protocol_info_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DlnaProtocolInfo {
    pub transport: DlnaTransportProtocol,
    pub ci: DlnaOrgConversion,
    pub profile: DlnaProfile,
}

/// Formats a DLNA `protocolInfo` string matching `dlna_write_protocol_info` in `dlna.hpp`.
pub fn dlna_write_protocol_info(
    info: &DlnaProtocolInfo,
    flags: u32,
    op: DlnaOrgOperation,
) -> String {
    let mut out = String::new();
    if info.transport == DlnaTransportProtocol::Http {
        out.push_str("http-get:*:");
    }
    out.push_str(&info.profile.mime);
    out.push(':');

    if info.profile.name != "*" {
        out.push_str("DLNA.ORG_PN=");
        out.push_str(&info.profile.name);
        out.push(';');
    }

    use std::fmt::Write as _;
    let _ = write!(
        out,
        "DLNA.ORG_OP={:02x};DLNA.ORG_CI={};DLNA.ORG_FLAGS={:08x}{:024x}",
        op as u8, info.ci as u8, flags, 0u32
    );
    out
}

/// Media library media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media library track type (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Media library file type (`vlc_ml_file_type_t`).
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

/// Media library thumbnail size slot (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Small = 0,
    Banner = 1,
}

/// Media library thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Media library thumbnail entry (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub mrl: String,
    pub status: VlcMlThumbnailStatus,
}

/// Media library track entry (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub codec: String,
    pub language: String,
    pub description: String,
    pub track_type: VlcMlTrackType,
    pub bitrate: u32,
}

/// Media library file entry (`vlc_ml_file_t`).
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

/// Media library media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub year: i32,
    pub duration_ms: i64,
    pub playcount: u32,
    pub progress: f64,
    pub title: String,
    pub filename: String,
    pub thumbnails: [VlcMlThumbnail; 2],
    pub is_favorite: bool,
    pub is_public: bool,
}

/// Media library album item (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub thumbnails: [VlcMlThumbnail; 2],
}

/// MIME type pair (`utils::MimeType`).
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

    pub fn combine(&self) -> String {
        format!("{}/{}", self.media_type, self.file_type)
    }
}

impl fmt::Display for MimeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.media_type, self.file_type)
    }
}

/// Resolves the UPnP MIME type for a media item and file extension (`utils::get_mimetype`).
///
/// Maps `"ts"` and `"mp3"` to `"mpeg"` so transcode muxer outputs are widely accepted by players.
pub fn get_mimetype(media_type: VlcMlMediaType, file_extension: &str) -> MimeType {
    let mime_end = match file_extension {
        "ts" | "mp3" => "mpeg",
        other => other,
    };
    match media_type {
        VlcMlMediaType::Audio => MimeType::new("audio", mime_end),
        VlcMlMediaType::Unknown | VlcMlMediaType::Video => MimeType::new("video", mime_end),
    }
}

/// Extracts the substring after the last `'.'`, or an empty string if none (`utils::file_extension`).
pub fn file_extension(file: &str) -> String {
    match file.rfind('.') {
        Some(pos) => file[pos + 1..].to_string(),
        None => String::new(),
    }
}

/// Builds the UPnP HTTP server base URL (`utils::get_server_url`).
pub fn get_server_url(server_ip: &str, server_port: u16) -> String {
    format!("http://{server_ip}:{server_port}/")
}

/// Builds the UPnP server data root directory path (`utils::get_root_dir`).
pub fn get_root_dir(pkg_data_dir: &str) -> String {
    format!("{pkg_data_dir}{UPNP_SERVER_SUBDIR}")
}

/// Checked variant of `get_root_dir` returning `VlcError::NotFound` if the system data dir is absent.
pub fn try_get_root_dir(pkg_data_dir: Option<&str>) -> VlcResult<String> {
    let path = pkg_data_dir
        .filter(|p| !p.is_empty())
        .ok_or_else(|| VlcError::NotFound("VLC_PKG_DATA_DIR is not configured".to_string()))?;
    Ok(get_root_dir(path))
}

/// Formats a socket address's IP component as a string (`utils::addr_to_string`).
pub fn addr_to_string(addr: &SocketAddr) -> String {
    addr.ip().to_string()
}

/// Formats an IP address as a string (`inet_ntop` equivalent).
pub fn ip_to_string(ip: &IpAddr) -> String {
    ip.to_string()
}

/// Returns references to all tracks of `media` matching `track_type` (`utils::get_media_tracks`).
pub fn get_media_tracks<'a>(
    media: &'a VlcMlMedia,
    track_type: VlcMlTrackType,
) -> Vec<&'a VlcMlMediaTrack> {
    media
        .tracks
        .iter()
        .filter(|track| track.track_type == track_type)
        .collect()
}

/// Returns references to all files of `media` matching `file_type` (`utils::get_media_files`).
pub fn get_media_files<'a>(
    media: &'a VlcMlMedia,
    file_type: VlcMlFileType,
) -> Vec<&'a VlcMlFile> {
    media
        .files
        .iter()
        .filter(|file| file.file_type == file_type)
        .collect()
}

/// Builds the small thumbnail URL for an album, or `""` if unavailable (`utils::album_thumbnail_url`).
pub fn album_thumbnail_url(album: &VlcMlAlbum, server_url: &str) -> String {
    let thumbnail = &album.thumbnails[VlcMlThumbnailSize::Small as usize];
    if thumbnail.status != VlcMlThumbnailStatus::Available {
        return String::new();
    }
    let ext = file_extension(&thumbnail.mrl);
    format!("{server_url}thumbnail/small/album/{}.{ext}", album.id)
}

/// Builds the thumbnail URL for a media item (`utils::thumbnail_url`).
pub fn thumbnail_url(media: &VlcMlMedia, size: VlcMlThumbnailSize, server_url: &str) -> String {
    let s_size = match size {
        VlcMlThumbnailSize::Small => "small",
        VlcMlThumbnailSize::Banner => "banner",
    };
    let thumbnail = &media.thumbnails[size as usize];
    let ext = file_extension(&thumbnail.mrl);
    format!("{server_url}thumbnail/{s_size}/media/{}.{ext}", media.id)
}

/// HTTP response header & DLNA protocolInfo helpers (`utils::http`).
pub mod http {
    use super::{
        DlnaOrgConversion, DlnaOrgOperation, DlnaProfile, DlnaProtocolInfo, DlnaTransportProtocol,
        MimeType, dlna_org_flags, dlna_write_protocol_info,
    };

    /// Pure-Rust representation of libupnp's `UpnpExtraHeaders` list node.
    #[derive(Debug, Clone, Eq, PartialEq)]
    pub struct UpnpExtraHeader {
        pub name: String,
        pub value: String,
        pub resp: String,
    }

    impl UpnpExtraHeader {
        pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
            let name = name.into();
            let value = value.into();
            let resp = format!("{name}: {value}");
            Self { name, value, resp }
        }

        pub fn set_resp(&mut self, name: &str, value: &str) {
            self.name.clear();
            self.name.push_str(name);
            self.value.clear();
            self.value.push_str(value);
            self.resp = format!("{name}: {value}");
        }
    }

    /// Finds an existing header in `list` by case-insensitive name (`get_hdr`).
    fn get_hdr<'a>(
        list: &'a mut [UpnpExtraHeader],
        name: &str,
    ) -> Option<&'a mut UpnpExtraHeader> {
        let lower_name = name.to_ascii_lowercase();
        list.iter_mut()
            .find(|hd| hd.name.to_ascii_lowercase() == lower_name)
    }

    /// Adds or updates a response header in `list` (`utils::http::add_response_hdr`).
    pub fn add_response_hdr(list: &mut Vec<UpnpExtraHeader>, name: &str, value: &str) {
        if let Some(hdr) = get_hdr(list, name) {
            hdr.set_resp(name, value);
        } else {
            list.push(UpnpExtraHeader::new(name, value));
        }
    }

    /// Computes the DLNA extra `protocolInfo` string for a given MIME type
    /// (`utils::http::get_dlna_extra_protocol_info`).
    pub fn get_dlna_extra_protocol_info(mime: &MimeType) -> String {
        let mut profile = match mime.media_type.as_str() {
            "audio" => DlnaProfile::default_audio(),
            "image" => DlnaProfile::default_image(),
            _ => DlnaProfile::default_video(),
        };
        profile.mime = mime.combine();

        let info = DlnaProtocolInfo {
            transport: DlnaTransportProtocol::Http,
            ci: DlnaOrgConversion::None,
            profile,
        };

        let flags = dlna_org_flags::STREAMING_TRANSFER_MODE
            | dlna_org_flags::BACKGROUND_TRANSFER_MODE
            | dlna_org_flags::CONNECTION_STALL
            | dlna_org_flags::DLNA_V15;
        let op = DlnaOrgOperation::Range;

        dlna_write_protocol_info(&info, flags, op)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};

    #[test]
    fn mimetype_and_file_extension() {
        assert_eq!(file_extension("movie.mkv"), "mkv");
        assert_eq!(file_extension("archive.tar.gz"), "gz");
        assert_eq!(file_extension("no_extension"), "");

        let ts_video = get_mimetype(VlcMlMediaType::Video, "ts");
        assert_eq!(ts_video.combine(), "video/mpeg");

        let mp3_audio = get_mimetype(VlcMlMediaType::Audio, "mp3");
        assert_eq!(mp3_audio.combine(), "audio/mpeg");

        let unknown_mkv = get_mimetype(VlcMlMediaType::Unknown, "mkv");
        assert_eq!(unknown_mkv.combine(), "video/mkv");
    }

    #[test]
    fn server_urls_root_dir_and_addrs() {
        let url = get_server_url("192.168.1.42", 49152);
        assert_eq!(url, "http://192.168.1.42:49152/");
        assert_eq!(get_root_dir("/usr/share/vlc"), "/usr/share/vlc/upnp_server/");
        assert!(try_get_root_dir(None).is_err());

        let v4 = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 5), 8080));
        let v6 = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 8080, 0, 0));
        assert_eq!(addr_to_string(&v4), "10.0.0.5");
        assert_eq!(addr_to_string(&v6), "::1");
    }

    #[test]
    fn media_filters_and_thumbnail_urls() {
        let mut media = VlcMlMedia {
            id: 77,
            tracks: vec![
                VlcMlMediaTrack {
                    track_type: VlcMlTrackType::Video,
                    codec: "h264".into(),
                    ..Default::default()
                },
                VlcMlMediaTrack {
                    track_type: VlcMlTrackType::Audio,
                    codec: "aac".into(),
                    ..Default::default()
                },
            ],
            files: vec![
                VlcMlFile {
                    file_type: VlcMlFileType::Main,
                    mrl: "file:///media/film.mp4".into(),
                    ..Default::default()
                },
                VlcMlFile {
                    file_type: VlcMlFileType::Subtitle,
                    mrl: "file:///media/film.srt".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        media.thumbnails[VlcMlThumbnailSize::Small as usize] = VlcMlThumbnail {
            mrl: "file:///thumbs/77.jpg".into(),
            status: VlcMlThumbnailStatus::Available,
        };
        media.thumbnails[VlcMlThumbnailSize::Banner as usize] = VlcMlThumbnail {
            mrl: "file:///thumbs/77_banner.png".into(),
            status: VlcMlThumbnailStatus::Available,
        };

        assert_eq!(get_media_tracks(&media, VlcMlTrackType::Audio).len(), 1);
        assert_eq!(get_media_files(&media, VlcMlFileType::Main).len(), 1);

        let srv = "http://127.0.0.1:49152/";
        assert_eq!(
            thumbnail_url(&media, VlcMlThumbnailSize::Small, srv),
            "http://127.0.0.1:49152/thumbnail/small/media/77.jpg"
        );
        assert_eq!(
            thumbnail_url(&media, VlcMlThumbnailSize::Banner, srv),
            "http://127.0.0.1:49152/thumbnail/banner/media/77.png"
        );

        let mut album = VlcMlAlbum {
            id: 9,
            thumbnails: Default::default(),
        };
        assert_eq!(album_thumbnail_url(&album, srv), "");
        album.thumbnails[VlcMlThumbnailSize::Small as usize] = VlcMlThumbnail {
            mrl: "file:///thumbs/album9.webp".into(),
            status: VlcMlThumbnailStatus::Available,
        };
        assert_eq!(
            album_thumbnail_url(&album, srv),
            "http://127.0.0.1:49152/thumbnail/small/album/9.webp"
        );
    }

    #[test]
    fn http_headers_and_dlna_protocol_info() {
        let mut headers = Vec::new();
        http::add_response_hdr(&mut headers, "Content-Type", "video/mp4");
        http::add_response_hdr(&mut headers, "content-type", "video/x-matroska");
        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].resp, "content-type: video/x-matroska");

        let video_info = http::get_dlna_extra_protocol_info(&MimeType::new("video", "mp4"));
        assert_eq!(
            video_info,
            "http-get:*:video/mp4:DLNA.ORG_PN=AVC_MP4_MP_SD;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );

        let audio_info = http::get_dlna_extra_protocol_info(&MimeType::new("audio", "mpeg"));
        assert_eq!(
            audio_info,
            "http-get:*:audio/mpeg:DLNA.ORG_PN=AAC_ISO_320;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );

        let image_info = http::get_dlna_extra_protocol_info(&MimeType::new("image", "jpeg"));
        assert_eq!(
            image_info,
            "http-get:*:image/jpeg:DLNA.ORG_PN=JPEG_MED;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );
    }
}
