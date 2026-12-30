//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/FileHandler.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/FileHandler.hpp`
//! - Copyright © 2021 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the common [`FileHandler`] interface used by the UPnP HTTP server to
//! inspect, open, read, and seek across local files, thumbnails, subtitles, or
//! live streams, together with [`parse_url`] for routing incoming UPnP URLs.

use std::io::SeekFrom;

use crate::prelude::*;

/// Standard C `SEEK_SET` origin constant.
pub const SEEK_SET: i32 = 0;
/// Standard C `SEEK_CUR` origin constant.
pub const SEEK_CUR: i32 = 1;
/// Standard C `SEEK_END` origin constant.
pub const SEEK_END: i32 = 2;

/// Minimum `libupnp` version using `<upnp/UpnpFileInfo.h>` instead of `<upnp/FileInfo.h>`.
pub const UPNP_VERSION_MIN_UPNP_FILE_INFO: u32 = 11400;

/// Seek origin matching `FileHandler::SeekType`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SeekType {
    /// Seek relative to the start of the stream (`SEEK_SET`).
    Set = SEEK_SET,
    /// Seek relative to the current stream position (`SEEK_CUR`).
    Current = SEEK_CUR,
    /// Seek relative to the end of the stream (`SEEK_END`).
    End = SEEK_END,
}

impl SeekType {
    /// Converts a raw C `whence` integer (`SEEK_SET`, `SEEK_CUR`, `SEEK_END`) to [`SeekType`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            SEEK_SET => Some(Self::Set),
            SEEK_CUR => Some(Self::Current),
            SEEK_END => Some(Self::End),
            _ => None,
        }
    }

    /// Returns the raw C `whence` integer for this seek origin.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }

    /// Converts `(self, offset)` into [`std::io::SeekFrom`], rejecting negative `Set` offsets.
    pub fn to_seek_from(self, offset: i64) -> VlcResult<SeekFrom> {
        match self {
            Self::Set => u64::try_from(offset)
                .map(SeekFrom::Start)
                .map_err(|_| VlcError::InvalidArg("negative SEEK_SET offset".to_owned())),
            Self::Current => Ok(SeekFrom::Current(offset)),
            Self::End => Ok(SeekFrom::End(offset)),
        }
    }

    /// Resolves a `(self, offset)` pair into an absolute byte position in `[0, u64::MAX]`.
    pub fn resolve_offset(
        self,
        offset: i64,
        current_pos: u64,
        total_size: Option<u64>,
    ) -> VlcResult<u64> {
        let base: i128 = match self {
            Self::Set => 0,
            Self::Current => i128::from(current_pos),
            Self::End => {
                let size = total_size
                    .ok_or_else(|| VlcError::Unsupported("stream size unavailable for SEEK_END".to_owned()))?;
                i128::from(size)
            }
        };
        let target = base + i128::from(offset);
        u64::try_from(target)
            .map_err(|_| VlcError::InvalidArg(format!("resolved seek offset out of range: {target}")))
    }
}

impl TryFrom<i32> for SeekType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        Self::from_raw(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid seek whence value: {value}")))
    }
}

/// Forward-declared VLC object descriptor (`struct vlc_object_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcObject {
    pub name: String,
}

impl VlcObject {
    /// Creates a new VLC object descriptor with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Pure-Rust representation of `libupnp`'s `UpnpFileInfo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpFileInfo {
    pub file_length: i64,
    pub last_modified: i64,
    pub is_directory: bool,
    pub is_readable: bool,
    pub content_type: String,
    pub extra_headers: Vec<(String, String)>,
}

impl Default for UpnpFileInfo {
    fn default() -> Self {
        Self {
            file_length: -1,
            last_modified: 0,
            is_directory: false,
            is_readable: true,
            content_type: String::new(),
            extra_headers: Vec::new(),
        }
    }
}

impl UpnpFileInfo {
    /// Creates an empty `UpnpFileInfo` with unknown length (`-1`) and readable flag set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `UpnpFileInfo_set_FileLength`.
    pub fn set_file_length(&mut self, file_length: i64) {
        self.file_length = file_length;
    }

    /// Mirrors `UpnpFileInfo_get_FileLength`.
    pub const fn file_length(&self) -> i64 {
        self.file_length
    }

    /// Mirrors `UpnpFileInfo_set_LastModified`.
    pub fn set_last_modified(&mut self, last_modified: i64) {
        self.last_modified = last_modified;
    }

    /// Mirrors `UpnpFileInfo_get_LastModified`.
    pub const fn last_modified(&self) -> i64 {
        self.last_modified
    }

    /// Mirrors `UpnpFileInfo_set_IsDirectory`.
    pub fn set_is_directory(&mut self, is_directory: bool) {
        self.is_directory = is_directory;
    }

    /// Mirrors `UpnpFileInfo_get_IsDirectory`.
    pub const fn is_directory(&self) -> bool {
        self.is_directory
    }

    /// Mirrors `UpnpFileInfo_set_IsReadable`.
    pub fn set_is_readable(&mut self, is_readable: bool) {
        self.is_readable = is_readable;
    }

    /// Mirrors `UpnpFileInfo_get_IsReadable`.
    pub const fn is_readable(&self) -> bool {
        self.is_readable
    }

    /// Mirrors `UpnpFileInfo_set_ContentType`.
    pub fn set_content_type(&mut self, content_type: impl Into<String>) {
        self.content_type = content_type.into();
    }

    /// Mirrors `UpnpFileInfo_get_ContentType`.
    pub fn content_type(&self) -> &str {
        &self.content_type
    }

    /// Appends an HTTP response header to the extra headers list.
    pub fn add_extra_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.extra_headers.push((name.into(), value.into()));
    }

    /// Mirrors `UpnpFileInfo_get_ExtraHeadersList`.
    pub fn extra_headers(&self) -> &[(String, String)] {
        &self.extra_headers
    }
}

/// Common interface reflecting the behaviour of UPnP file handlers.
///
/// Used by the UPnP HTTP server to serve the content of a named resource,
/// whether backed by the local filesystem, medialibrary assets, or live streams.
pub trait FileHandler {
    /// Populates `info` with length, modification timestamp, MIME type, and headers.
    fn get_info(&mut self, info: &mut UpnpFileInfo) -> bool;

    /// Opens the underlying resource using an optional parent [`VlcObject`].
    fn open(&mut self, parent: Option<&VlcObject>) -> bool;

    /// Reads up to `buffer.len()` bytes into `buffer`, returning the number of bytes read.
    fn read(&mut self, buffer: &mut [u8]) -> usize;

    /// Seeks to `offset` relative to `seek_type`, returning `true` on success.
    fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool;
}

/// Thumbnail size categories recognized in UPnP thumbnail URLs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThumbnailSize {
    Small,
    Banner,
}

/// Thumbnail entity kinds recognized in UPnP thumbnail URLs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ThumbnailTarget {
    Media,
    Album,
}

/// Parsed representation of a UPnP server request path.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum UpnpRoute {
    Media {
        profile: String,
        id: i64,
        extension: String,
    },
    Thumbnail {
        size: ThumbnailSize,
        target: ThumbnailTarget,
        id: i64,
        extension: String,
    },
    Subtitle {
        id: i64,
        extension: String,
    },
}

/// Pure-Rust mirror of `namespace ml` from `FileHandler.hpp`.
pub mod ml {
    use std::collections::HashMap;

    use crate::prelude::VlcMeta;

    use super::{ThumbnailSize, ThumbnailTarget};

    /// Registered resource descriptor served by [`super::parse_url`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MediaResource {
        pub mrl: String,
        pub content_type: String,
        pub data: Vec<u8>,
        pub last_modified: i64,
        pub meta: VlcMeta,
    }

    impl MediaResource {
        /// Creates a new media resource entry.
        pub fn new(
            mrl: impl Into<String>,
            content_type: impl Into<String>,
            data: Vec<u8>,
            last_modified: i64,
        ) -> Self {
            Self {
                mrl: mrl.into(),
                content_type: content_type.into(),
                data,
                last_modified,
                meta: VlcMeta::new(),
            }
        }
    }

    /// Context holding medialibrary resources (`ml::MediaLibraryContext`).
    #[derive(Debug, Clone, Default, Eq, PartialEq)]
    pub struct MediaLibraryContext {
        media: HashMap<i64, MediaResource>,
        thumbnails: HashMap<(ThumbnailTarget, ThumbnailSize, i64), MediaResource>,
        subtitles: HashMap<i64, MediaResource>,
    }

    impl MediaLibraryContext {
        /// Creates an empty medialibrary context.
        pub fn new() -> Self {
            Self::default()
        }

        /// Registers a media resource by medialibrary ID.
        pub fn register_media(&mut self, id: i64, resource: MediaResource) {
            self.media.insert(id, resource);
        }

        /// Registers a thumbnail resource by target kind, size, and ID.
        pub fn register_thumbnail(
            &mut self,
            target: ThumbnailTarget,
            size: ThumbnailSize,
            id: i64,
            resource: MediaResource,
        ) {
            self.thumbnails.insert((target, size, id), resource);
        }

        /// Registers a subtitle resource by parent media ID.
        pub fn register_subtitle(&mut self, media_id: i64, resource: MediaResource) {
            self.subtitles.insert(media_id, resource);
        }

        /// Looks up a registered media resource by ID.
        pub fn get_media(&self, id: i64) -> Option<&MediaResource> {
            self.media.get(&id)
        }

        /// Looks up a registered thumbnail resource.
        pub fn get_thumbnail(
            &self,
            target: ThumbnailTarget,
            size: ThumbnailSize,
            id: i64,
        ) -> Option<&MediaResource> {
            self.thumbnails.get(&(target, size, id))
        }

        /// Looks up a registered subtitle resource by parent media ID.
        pub fn get_subtitle(&self, media_id: i64) -> Option<&MediaResource> {
            self.subtitles.get(&media_id)
        }
    }
}

/// In-memory [`FileHandler`] implementation backed by an [`ml::MediaResource`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MemoryFileHandler {
    resource: ml::MediaResource,
    opened: bool,
    position: usize,
}

impl MemoryFileHandler {
    /// Creates a new closed [`MemoryFileHandler`] for `resource`.
    pub fn new(resource: ml::MediaResource) -> Self {
        Self {
            resource,
            opened: false,
            position: 0,
        }
    }

    /// Returns whether [`FileHandler::open`] has been called successfully.
    pub const fn is_open(&self) -> bool {
        self.opened
    }

    /// Returns the current byte cursor position.
    pub const fn position(&self) -> usize {
        self.position
    }
}

impl FileHandler for MemoryFileHandler {
    fn get_info(&mut self, info: &mut UpnpFileInfo) -> bool {
        info.set_content_type(self.resource.content_type.clone());
        info.set_file_length(self.resource.data.len() as i64);
        info.set_last_modified(self.resource.last_modified);
        info.add_extra_header("contentfeatures.dlna.org", "DLNA.ORG_OP=01");
        true
    }

    fn open(&mut self, _parent: Option<&VlcObject>) -> bool {
        self.opened = true;
        self.position = 0;
        true
    }

    fn read(&mut self, buffer: &mut [u8]) -> usize {
        if !self.opened || self.position >= self.resource.data.len() {
            return 0;
        }
        let available = &self.resource.data[self.position..];
        let count = buffer.len().min(available.len());
        buffer[..count].copy_from_slice(&available[..count]);
        self.position += count;
        count
    }

    fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool {
        if !self.opened {
            return false;
        }
        let total = Some(self.resource.data.len() as u64);
        let Ok(target) = seek_type.resolve_offset(offset, self.position as u64, total) else {
            return false;
        };
        if target > self.resource.data.len() as u64 {
            return false;
        }
        self.position = target as usize;
        true
    }
}

fn parse_id_and_extension(token: &str) -> Option<(i64, String)> {
    let (id_part, ext_part) = match token.split_once('.') {
        Some((id, ext)) => (id, ext),
        None => (token, ""),
    };
    let id = id_part.parse::<i64>().ok()?;
    Some((id, ext_part.to_owned()))
}

/// Parses a UPnP request URL path into a structured [`UpnpRoute`].
///
/// Supported routes:
/// - `/media/<profile>/<id>[.<ext>]`
/// - `/thumbnail/<small|banner>/<media|album>/<id>[.<ext>]`
/// - `/subtitle/<id>[.<ext>]`
pub fn parse_route(url: &str) -> Option<UpnpRoute> {
    let rest = url.strip_prefix('/')?;
    let (kind, tail) = rest.split_once('/')?;
    match kind {
        "media" => {
            let (profile, item) = tail.split_once('/')?;
            if profile.is_empty() {
                return None;
            }
            let (id, extension) = parse_id_and_extension(item)?;
            Some(UpnpRoute::Media {
                profile: profile.to_owned(),
                id,
                extension,
            })
        }
        "thumbnail" => {
            let (size_tok, rest) = tail.split_once('/')?;
            let size = match size_tok {
                "small" => ThumbnailSize::Small,
                "banner" => ThumbnailSize::Banner,
                _ => return None,
            };
            let (target_tok, item) = rest.split_once('/')?;
            let target = match target_tok {
                "media" => ThumbnailTarget::Media,
                "album" => ThumbnailTarget::Album,
                _ => return None,
            };
            let (id, extension) = parse_id_and_extension(item)?;
            Some(UpnpRoute::Thumbnail {
                size,
                target,
                id,
                extension,
            })
        }
        "subtitle" => {
            let (id, extension) = parse_id_and_extension(tail)?;
            Some(UpnpRoute::Subtitle { id, extension })
        }
        _ => None,
    }
}

/// Parses `url` and returns the matching [`FileHandler`] implementation from `ml`.
pub fn parse_url(url: &str, ml: &ml::MediaLibraryContext) -> Option<Box<dyn FileHandler>> {
    let route = parse_route(url)?;
    let resource = match route {
        UpnpRoute::Media { id, .. } => ml.get_media(id)?.clone(),
        UpnpRoute::Thumbnail {
            size, target, id, ..
        } => ml.get_thumbnail(target, size, id)?.clone(),
        UpnpRoute::Subtitle { id, .. } => ml.get_subtitle(id)?.clone(),
    };
    Some(Box::new(MemoryFileHandler::new(resource)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seek_type_conversions_and_resolution() {
        assert_eq!(SeekType::from_raw(SEEK_SET), Some(SeekType::Set));
        assert_eq!(SeekType::from_raw(SEEK_CUR), Some(SeekType::Current));
        assert_eq!(SeekType::from_raw(SEEK_END), Some(SeekType::End));
        assert_eq!(SeekType::from_raw(99), None);
        assert!(SeekType::try_from(-1).is_err());

        assert_eq!(SeekType::Set.to_seek_from(12), Ok(SeekFrom::Start(12)));
        assert!(SeekType::Set.to_seek_from(-1).is_err());

        assert_eq!(SeekType::Set.resolve_offset(5, 20, Some(100)), Ok(5));
        assert_eq!(SeekType::Current.resolve_offset(-3, 20, Some(100)), Ok(17));
        assert_eq!(SeekType::End.resolve_offset(-10, 0, Some(100)), Ok(90));
        assert!(SeekType::End.resolve_offset(0, 0, None).is_err());
        assert!(SeekType::Current.resolve_offset(-25, 20, Some(100)).is_err());
    }

    #[test]
    fn parse_route_handles_valid_and_invalid_urls() {
        assert_eq!(
            parse_route("/media/native/42.mkv"),
            Some(UpnpRoute::Media {
                profile: "native".to_owned(),
                id: 42,
                extension: "mkv".to_owned(),
            })
        );
        assert_eq!(
            parse_route("/thumbnail/small/album/7.jpg"),
            Some(UpnpRoute::Thumbnail {
                size: ThumbnailSize::Small,
                target: ThumbnailTarget::Album,
                id: 7,
                extension: "jpg".to_owned(),
            })
        );
        assert_eq!(
            parse_route("/subtitle/19.srt"),
            Some(UpnpRoute::Subtitle {
                id: 19,
                extension: "srt".to_owned(),
            })
        );

        assert_eq!(parse_route("media/native/42.mkv"), None);
        assert_eq!(parse_route("/media//42.mkv"), None);
        assert_eq!(parse_route("/thumbnail/large/media/1.png"), None);
        assert_eq!(parse_route("/unknown/1.bin"), None);
        assert_eq!(parse_route("/subtitle/not_an_id.srt"), None);
    }

    #[test]
    fn parse_url_and_memory_handler_io_cycle() {
        let mut ctx = ml::MediaLibraryContext::new();
        ctx.register_media(
            42,
            ml::MediaResource::new(
                "file:///media/clip.bin",
                "application/octet-stream",
                b"0123456789".to_vec(),
                1_700_000_000,
            ),
        );

        assert!(parse_url("/media/native/99.bin", &ctx).is_none());

        let mut handler = parse_url("/media/native/42.bin", &ctx).expect("handler must exist");
        let mut info = UpnpFileInfo::new();
        assert!(handler.get_info(&mut info));
        assert_eq!(info.file_length(), 10);
        assert_eq!(info.last_modified(), 1_700_000_000);
        assert_eq!(info.content_type(), "application/octet-stream");
        assert_eq!(
            info.extra_headers(),
            &[(
                "contentfeatures.dlna.org".to_owned(),
                "DLNA.ORG_OP=01".to_owned()
            )]
        );

        let obj = VlcObject::new("upnp_http");
        assert!(handler.open(Some(&obj)));

        let mut buf = [0u8; 4];
        assert_eq!(handler.read(&mut buf), 4);
        assert_eq!(&buf, b"0123");

        assert!(handler.seek(SeekType::End, -3));
        assert_eq!(handler.read(&mut buf), 3);
        assert_eq!(&buf[..3], b"789");
        assert_eq!(handler.read(&mut buf), 0);

        assert!(handler.seek(SeekType::Current, -5));
        assert_eq!(handler.read(&mut buf), 4);
        assert_eq!(&buf, b"5678");
        assert!(!handler.seek(SeekType::Set, 999));
    }
}
