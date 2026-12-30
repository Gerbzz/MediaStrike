//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/FileHandler.cpp`
//! (and companion contracts from `FileHandler.hpp`, `ml.hpp`, and `utils.hpp`).
//!
//! Upstream copyright and license:
//! - Copyright (C) 2021-2024 VLC authors and VideoLAN
//! - Author: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;

use crate::prelude::*;

/// DLNA HTTP response header for content feature flags.
pub const DLNA_CONTENT_FEATURE: &str = "contentfeatures.dlna.org";

/// Default DLNA operation range flag advertised by `MLFileHandler::get_info`.
pub const DLNA_ORG_OP_RANGE: &str = "DLNA.ORG_OP=01";

/// Seek origin matching `FileHandler::SeekType` (`SEEK_SET`, `SEEK_CUR`, `SEEK_END`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SeekType {
    Set,
    Current,
    End,
}

/// Media library media kind (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media library file role (`vlc_ml_file_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FileType {
    #[default]
    Unknown,
    Main,
    External,
    Subtitles,
}

/// Thumbnail slot size (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThumbnailSize {
    Small = 0,
    Banner = 1,
}

/// Thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Media library thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlThumbnail {
    pub mrl: String,
    pub status: ThumbnailStatus,
}

/// Media library file descriptor (`vlc_ml_file_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlFileEntry {
    pub mrl: String,
    pub file_type: FileType,
    pub size: i64,
    pub last_modification_date: i64,
}

/// Media library media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlMedia {
    pub id: i64,
    pub media_type: MediaType,
    pub is_public: bool,
    pub files: Vec<MlFileEntry>,
    pub thumbnails: [MlThumbnail; 2],
}

/// Media library album item (`vlc_ml_album_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlAlbum {
    pub id: i64,
    pub thumbnails: [MlThumbnail; 2],
    pub public_track_count: usize,
}

/// Owned file metadata extracted from `vlc_ml_file_t` (`struct MLFile`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MlFile {
    pub mrl: String,
    pub size: i64,
    pub last_modification: i64,
}

/// Split MIME type (`utils::MimeType`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

    /// Combines `"<media_type>/<file_type>"`, matching `utils::MimeType::combine()`.
    pub fn combine(&self) -> String {
        format!("{}/{}", self.media_type, self.file_type)
    }
}

/// Maps a media library media type and file extension to a `MimeType`
/// (`utils::get_mimetype`).
pub fn get_mimetype(media_type: MediaType, file_extension: &str) -> MimeType {
    let mime_end = match file_extension {
        "ts" | "mp3" => "mpeg",
        other => other,
    };
    let category = match media_type {
        MediaType::Audio => "audio",
        MediaType::Unknown | MediaType::Video => "video",
    };
    MimeType::new(category, mime_end)
}

/// UPnP virtual file metadata populated by `FileHandler::get_info` (`UpnpFileInfo`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UpnpFileInfo {
    pub content_type: String,
    pub file_length: i64,
    pub last_modified: i64,
    pub extra_headers: Vec<(String, String)>,
}

impl UpnpFileInfo {
    /// Adds or replaces an HTTP response header case-insensitively, matching
    /// `utils::http::add_response_hdr`.
    pub fn add_response_hdr(&mut self, name: &str, value: &str) {
        let lower_name = name.to_ascii_lowercase();
        if let Some(existing) = self
            .extra_headers
            .iter_mut()
            .find(|(k, _)| k.to_ascii_lowercase() == lower_name)
        {
            existing.0 = name.to_string();
            existing.1 = value.to_string();
        } else {
            self.extra_headers
                .push((name.to_string(), value.to_string()));
        }
    }
}

/// Abstract readable and seekable VLC stream (`stream_t`).
pub trait VlcStream {
    fn tell(&self) -> u64;
    fn get_size(&self) -> VlcResult<u64>;
    fn read(&mut self, buffer: &mut [u8]) -> usize;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
}

/// Factory for opening MRLs into `VlcStream` instances (`vlc_stream_NewMRL`).
pub trait StreamOpener {
    fn open_mrl(&self, mrl: &str) -> VlcResult<Box<dyn VlcStream>>;
}

/// In-memory `VlcStream` implementation suitable for deterministic playback and tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: u64,
}

impl MemoryStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }
}

impl VlcStream for MemoryStream {
    fn tell(&self) -> u64 {
        self.pos
    }

    fn get_size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn read(&mut self, buffer: &mut [u8]) -> usize {
        let start = self.pos as usize;
        if start >= self.data.len() {
            return 0;
        }
        let available = &self.data[start..];
        let count = available.len().min(buffer.len());
        buffer[..count].copy_from_slice(&available[..count]);
        self.pos = self.pos.saturating_add(count as u64);
        count
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if offset > self.data.len() as u64 {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {offset} exceeds stream size {}",
                self.data.len()
            )));
        }
        self.pos = offset;
        Ok(())
    }
}

/// In-memory MRL-to-stream registry for `StreamOpener`.
#[derive(Debug, Clone, Default)]
pub struct InMemoryStreamOpener {
    streams: HashMap<String, Vec<u8>>,
}

impl InMemoryStreamOpener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, mrl: impl Into<String>, bytes: Vec<u8>) {
        self.streams.insert(mrl.into(), bytes);
    }
}

impl StreamOpener for InMemoryStreamOpener {
    fn open_mrl(&self, mrl: &str) -> VlcResult<Box<dyn VlcStream>> {
        match self.streams.get(mrl) {
            Some(bytes) => Ok(Box::new(MemoryStream::new(bytes.clone()))),
            None => Err(VlcError::NotFound(format!("unknown MRL: {mrl}"))),
        }
    }
}

/// Media library lookup interface mirroring `ml::MediaLibraryContext`.
pub trait MediaLibraryProvider {
    fn share_private_media(&self) -> bool;
    fn get_media(&self, id: i64) -> VlcResult<MlMedia>;
    fn get_album(&self, id: i64) -> VlcResult<MlAlbum>;
}

/// In-memory media library enforcing upstream `ml::Object::get` privacy rules.
#[derive(Debug, Clone, Default)]
pub struct InMemoryMediaLibrary {
    pub share_private_media: bool,
    media: HashMap<i64, MlMedia>,
    albums: HashMap<i64, MlAlbum>,
}

impl InMemoryMediaLibrary {
    pub fn new(share_private_media: bool) -> Self {
        Self {
            share_private_media,
            media: HashMap::new(),
            albums: HashMap::new(),
        }
    }

    pub fn insert_media(&mut self, media: MlMedia) {
        self.media.insert(media.id, media);
    }

    pub fn insert_album(&mut self, album: MlAlbum) {
        self.albums.insert(album.id, album);
    }
}

impl MediaLibraryProvider for InMemoryMediaLibrary {
    fn share_private_media(&self) -> bool {
        self.share_private_media
    }

    fn get_media(&self, id: i64) -> VlcResult<MlMedia> {
        let media = self
            .media
            .get(&id)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("Unknown element: media {id}")))?;
        if !self.share_private_media && !media.is_public {
            return Err(VlcError::Generic("Private element".to_string()));
        }
        Ok(media)
    }

    fn get_album(&self, id: i64) -> VlcResult<MlAlbum> {
        let album = self
            .albums
            .get(&id)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("Unknown element: album {id}")))?;
        if !self.share_private_media && album.public_track_count == 0 {
            return Err(VlcError::Generic("Private element".to_string()));
        }
        Ok(album)
    }
}

/// Common UPnP HTTP file handler interface (`class FileHandler`).
pub trait FileHandler {
    fn get_info(&self, info: &mut UpnpFileInfo) -> bool;
    fn open(&mut self, opener: &dyn StreamOpener) -> bool;
    fn read(&mut self, buffer: &mut [u8]) -> usize;
    fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool;
}

/// Usual filesystem `FileHandler` implementation for non-transcoded local
/// media, thumbnails, and subtitles (`class MLFileHandler`).
pub struct MlFileHandler {
    pub file: MlFile,
    pub mime_type: MimeType,
    stream: Option<Box<dyn VlcStream>>,
}

impl MlFileHandler {
    pub fn new(file: MlFile, mime_type: MimeType) -> Self {
        Self {
            file,
            mime_type,
            stream: None,
        }
    }
}

impl FileHandler for MlFileHandler {
    fn get_info(&self, info: &mut UpnpFileInfo) -> bool {
        info.content_type = self.mime_type.combine();
        info.file_length = self.file.size;
        info.last_modified = self.file.last_modification;
        info.add_response_hdr(DLNA_CONTENT_FEATURE, DLNA_ORG_OP_RANGE);
        true
    }

    fn open(&mut self, opener: &dyn StreamOpener) -> bool {
        self.stream = opener.open_mrl(&self.file.mrl).ok();
        self.stream.is_some()
    }

    fn read(&mut self, buffer: &mut [u8]) -> usize {
        match self.stream.as_mut() {
            Some(stream) => stream.read(buffer),
            None => 0,
        }
    }

    fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool {
        let Some(stream) = self.stream.as_mut() else {
            return false;
        };
        let base = match seek_type {
            SeekType::Set => 0u64,
            SeekType::Current => stream.tell(),
            SeekType::End => match stream.get_size() {
                Ok(size) => size,
                Err(_) => return false,
            },
        };
        let Some(real_offset) = base.checked_add_signed(offset) else {
            return false;
        };
        stream.seek(real_offset).is_ok()
    }
}

/// Parses `<id>.<ext>` tokens into `(id, extension)` as in `get_ml_object`.
fn parse_ml_object_token(token: &str) -> Option<(i64, &str)> {
    let (id_part, extension) = token.split_once('.').unwrap_or((token, ""));
    let ml_id = id_part.parse::<i64>().ok()?;
    Some((ml_id, extension))
}

fn first_media_file(media: &MlMedia, file_type: FileType) -> Option<&MlFileEntry> {
    media.files.iter().find(|f| f.file_type == file_type)
}

fn parse_media_url(rest: &str, ml: &dyn MediaLibraryProvider) -> Option<MlFileHandler> {
    let (profile, token) = rest.split_once('/')?;
    if profile != "native" {
        // Upstream note: TODO Select a transcode profile.
    }

    let (ml_id, extension) = parse_ml_object_token(token)?;
    let media = ml.get_media(ml_id).ok()?;
    let main_file = first_media_file(&media, FileType::Main)?;

    let mime_type = get_mimetype(media.media_type, extension);
    Some(MlFileHandler::new(
        MlFile {
            mrl: main_file.mrl.clone(),
            size: main_file.size,
            last_modification: main_file.last_modification_date,
        },
        mime_type,
    ))
}

fn parse_thumbnail_url(rest: &str, ml: &dyn MediaLibraryProvider) -> Option<MlFileHandler> {
    let (size_token, after_size) = rest.split_once('/')?;
    let size = match size_token {
        "small" => ThumbnailSize::Small,
        "banner" => ThumbnailSize::Banner,
        _ => return None,
    };

    let (kind, token) = after_size.split_once('/')?;
    let (ml_id, extension) = parse_ml_object_token(token)?;
    let thumb_idx = size as usize;

    let mrl = match kind {
        "media" => {
            let media = ml.get_media(ml_id).ok()?;
            let thumb = &media.thumbnails[thumb_idx];
            if thumb.status == ThumbnailStatus::Available {
                thumb.mrl.clone()
            } else {
                String::new()
            }
        }
        "album" => {
            let album = ml.get_album(ml_id).ok()?;
            let thumb = &album.thumbnails[thumb_idx];
            if thumb.status == ThumbnailStatus::Available {
                thumb.mrl.clone()
            } else {
                String::new()
            }
        }
        _ => return None,
    };

    if mrl.is_empty() {
        return None;
    }

    Some(MlFileHandler::new(
        MlFile {
            mrl,
            size: -1,
            last_modification: 0,
        },
        MimeType::new("image", extension),
    ))
}

fn parse_subtitle_url(rest: &str, ml: &dyn MediaLibraryProvider) -> Option<MlFileHandler> {
    let (ml_id, extension) = parse_ml_object_token(rest)?;
    let media = ml.get_media(ml_id).ok()?;
    let sub = first_media_file(&media, FileType::Subtitles)?;

    Some(MlFileHandler::new(
        MlFile {
            mrl: sub.mrl.clone(),
            size: sub.size,
            last_modification: sub.last_modification_date,
        },
        MimeType::new("text", extension),
    ))
}

/// Parses a UPnP HTTP request path and constructs the corresponding
/// `FileHandler` (`parse_url`).
pub fn parse_url(url: &str, ml: &dyn MediaLibraryProvider) -> Option<Box<dyn FileHandler>> {
    let after_leading_slash = url.strip_prefix('/')?;
    let (route, rest) = after_leading_slash.split_once('/')?;
    let handler = match route {
        "media" => parse_media_url(rest, ml)?,
        "thumbnail" => parse_thumbnail_url(rest, ml)?,
        "subtitle" => parse_subtitle_url(rest, ml)?,
        _ => return None,
    };
    Some(Box::new(handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_library(share_private: bool) -> InMemoryMediaLibrary {
        let mut ml = InMemoryMediaLibrary::new(share_private);
        ml.insert_media(MlMedia {
            id: 42,
            media_type: MediaType::Audio,
            is_public: true,
            files: vec![
                MlFileEntry {
                    mrl: "file:///music/track42.mp3".to_string(),
                    file_type: FileType::Main,
                    size: 10,
                    last_modification_date: 1_700_000_000,
                },
                MlFileEntry {
                    mrl: "file:///music/track42.srt".to_string(),
                    file_type: FileType::Subtitles,
                    size: 128,
                    last_modification_date: 1_700_000_100,
                },
            ],
            thumbnails: [
                MlThumbnail {
                    mrl: "file:///thumbs/media42_small.jpg".to_string(),
                    status: ThumbnailStatus::Available,
                },
                MlThumbnail::default(),
            ],
        });
        ml.insert_media(MlMedia {
            id: 99,
            media_type: MediaType::Video,
            is_public: false,
            files: vec![MlFileEntry {
                mrl: "file:///videos/private99.ts".to_string(),
                file_type: FileType::Main,
                size: 4096,
                last_modification_date: 1_700_000_200,
            }],
            thumbnails: Default::default(),
        });
        ml.insert_album(MlAlbum {
            id: 7,
            thumbnails: [
                MlThumbnail::default(),
                MlThumbnail {
                    mrl: "file:///thumbs/album7_banner.png".to_string(),
                    status: ThumbnailStatus::Available,
                },
            ],
            public_track_count: 3,
        });
        ml
    }

    #[test]
    fn parses_media_url_and_populates_dlna_info_and_streams() {
        let ml = sample_library(false);
        let mut handler = parse_url("/media/native/42.mp3", &ml).expect("valid media URL");

        let mut info = UpnpFileInfo::default();
        assert!(handler.get_info(&mut info));
        assert_eq!(info.content_type, "audio/mpeg");
        assert_eq!(info.file_length, 10);
        assert_eq!(info.last_modified, 1_700_000_000);
        assert_eq!(
            info.extra_headers,
            vec![(
                DLNA_CONTENT_FEATURE.to_string(),
                DLNA_ORG_OP_RANGE.to_string()
            )]
        );

        let mut opener = InMemoryStreamOpener::new();
        opener.insert("file:///music/track42.mp3", b"0123456789".to_vec());
        assert!(handler.open(&opener));

        let mut buf = [0u8; 4];
        assert_eq!(handler.read(&mut buf), 4);
        assert_eq!(&buf, b"0123");

        assert!(handler.seek(SeekType::Current, 2));
        assert_eq!(handler.read(&mut buf), 4);
        assert_eq!(&buf, b"6789");

        assert!(handler.seek(SeekType::End, -3));
        let mut tail = [0u8; 3];
        assert_eq!(handler.read(&mut tail), 3);
        assert_eq!(&tail, b"789");

        assert!(handler.seek(SeekType::Set, 1));
        assert_eq!(handler.read(&mut tail), 3);
        assert_eq!(&tail, b"123");

        assert!(!handler.seek(SeekType::Set, -1));
        assert!(!handler.seek(SeekType::End, 1));
    }

    #[test]
    fn parses_thumbnail_and_subtitle_urls() {
        let ml = sample_library(false);

        let media_thumb = parse_url("/thumbnail/small/media/42.jpg", &ml).unwrap();
        let mut info = UpnpFileInfo::default();
        assert!(media_thumb.get_info(&mut info));
        assert_eq!(info.content_type, "image/jpg");
        assert_eq!(info.file_length, -1);
        assert_eq!(info.last_modified, 0);

        let album_thumb = parse_url("/thumbnail/banner/album/7.png", &ml).unwrap();
        let mut album_info = UpnpFileInfo::default();
        assert!(album_thumb.get_info(&mut album_info));
        assert_eq!(album_info.content_type, "image/png");

        let sub = parse_url("/subtitle/42.srt", &ml).unwrap();
        let mut sub_info = UpnpFileInfo::default();
        assert!(sub.get_info(&mut sub_info));
        assert_eq!(sub_info.content_type, "text/srt");
        assert_eq!(sub_info.file_length, 128);
    }

    #[test]
    fn enforces_privacy_and_rejects_malformed_urls() {
        let private_hidden = sample_library(false);
        assert!(parse_url("/media/native/99.ts", &private_hidden).is_none());

        let private_shared = sample_library(true);
        let shared = parse_url("/media/native/99.ts", &private_shared).unwrap();
        let mut info = UpnpFileInfo::default();
        assert!(shared.get_info(&mut info));
        assert_eq!(info.content_type, "video/mpeg");

        assert!(parse_url("media/native/42.mp3", &private_shared).is_none());
        assert!(parse_url("/unknown/42.mp3", &private_shared).is_none());
        assert!(parse_url("/thumbnail/huge/media/42.jpg", &private_shared).is_none());
        assert!(parse_url("/thumbnail/banner/media/42.jpg", &private_shared).is_none());
        assert!(parse_url("/media/native/bad_id.mp3", &private_shared).is_none());
        assert!(parse_url("/subtitle/99.srt", &private_shared).is_none());
    }
}
