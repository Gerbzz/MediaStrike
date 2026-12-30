//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/Item.cpp`
//! (and its paired interface `modules/control/upnp_server/cds/Item.hpp`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/control/upnp_server/cds/Item.cpp`
//! - Copyright © 2024 VLC authors and VideoLAN (Alaric Senat)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::prelude::*;

/// Number of thumbnail size slots defined by `vlc_ml_thumbnail_size_t`.
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// DLNA transport protocol (`dlna_transport_protocol_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DlnaTransportProtocol {
    Unknown,
    Http,
    Rtp,
    Any,
}

/// DLNA conversion indicator (`dlna_org_conversion_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum DlnaOrgConversion {
    None = 0,
    Transcoded = 1,
}

/// DLNA operation flags (`dlna_org_operation_t`).
pub const DLNA_ORG_OPERATION_NONE: u8 = 0x00;
pub const DLNA_ORG_OPERATION_RANGE: u8 = 0x01;
pub const DLNA_ORG_OPERATION_TIMESEEK: u8 = 0x10;

/// DLNA.ORG_FLAGS bitmask constants (`dlna_org_flags_t`).
pub const DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE: u32 = 1 << 24;
pub const DLNA_ORG_FLAG_BACKGROUND_TRANSFER_MODE: u32 = 1 << 22;
pub const DLNA_ORG_FLAG_CONNECTION_STALL: u32 = 1 << 21;
pub const DLNA_ORG_FLAG_DLNA_V15: u32 = 1 << 20;

/// Default DLNA profile name constants from `profile_names.hpp`.
pub const DEFAULT_AUDIO_PROFILE_NAME: &str = "AAC_ISO_320";
pub const DEFAULT_VIDEO_PROFILE_NAME: &str = "AVC_MP4_MP_SD";
pub const DEFAULT_IMAGE_PROFILE_NAME: &str = "JPEG_MED";

/// Media library media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Media library media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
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

/// Media library track type (`vlc_ml_track_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Media library thumbnail size (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum VlcMlThumbnailSize {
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

/// Media library thumbnail record (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlThumbnail {
    pub psz_mrl: String,
    pub i_status: VlcMlThumbnailStatus,
}

/// Media library file record (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub psz_mrl: String,
    pub i_size: i64,
    pub i_last_modification_date: i64,
    pub i_type: VlcMlFileType,
    pub b_external: bool,
    pub b_removable: bool,
    pub b_present: bool,
}

/// Media library track specific payload (`vlc_ml_media_track_t` union fields).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlVideoTrackInfo {
    pub i_height: u32,
    pub i_width: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_fps_num: u32,
    pub i_fps_den: u32,
}

/// Media library audio track specific payload.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAudioTrackInfo {
    pub i_nb_channels: u32,
    pub i_sample_rate: u32,
}

/// Media library track record (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaTrack {
    pub psz_codec: String,
    pub psz_language: String,
    pub psz_description: String,
    pub i_type: VlcMlTrackType,
    pub i_bitrate: u32,
    pub video: VlcMlVideoTrackInfo,
    pub audio: VlcMlAudioTrackInfo,
    pub subtitle_encoding: String,
}

/// Album-track association on a media item (`vlc_ml_media_t::album_track`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbumTrack {
    pub i_artist_id: i64,
    pub i_album_id: i64,
    pub i_genre_id: i64,
    pub i_track_nb: i32,
    pub i_disc_nb: i32,
}

/// Media library media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMlMedia {
    pub i_id: i64,
    pub i_type: VlcMlMediaType,
    pub i_subtype: VlcMlMediaSubtype,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlMediaTrack>,
    pub i_year: i32,
    /// Duration in milliseconds.
    pub i_duration: i64,
    pub i_playcount: u32,
    pub f_progress: f64,
    pub i_last_played_date: i64,
    pub psz_title: String,
    pub psz_filename: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub b_is_favorite: bool,
    pub b_is_public: bool,
    pub album_track: VlcMlAlbumTrack,
}

/// Media library album record (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub i_id: i64,
    pub psz_title: String,
    pub psz_summary: String,
    pub thumbnails: [VlcMlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
    pub psz_artist: String,
    pub i_artist_id: i64,
    pub i_nb_tracks: u32,
    pub i_nb_present_tracks: u32,
    pub i_nb_discs: u32,
    /// Duration in milliseconds.
    pub i_duration: i64,
    pub i_year: u32,
    pub b_is_favorite: bool,
}

/// In-memory MediaLibrary context (`ml::MediaLibraryContext`), providing safe lookup
/// and privacy filtering matching `ml::Media::get` and `ml::Album::get`.
#[derive(Debug, Clone, Default)]
pub struct MediaLibraryContext {
    pub share_private_media: bool,
    pub server_url: String,
    pub media: HashMap<i64, VlcMlMedia>,
    pub albums: HashMap<i64, VlcMlAlbum>,
    pub album_public_track_counts: HashMap<i64, usize>,
}

impl MediaLibraryContext {
    /// Create a new `MediaLibraryContext` with the given server base URL and privacy mode.
    pub fn new(server_url: impl Into<String>, share_private_media: bool) -> Self {
        let mut url = server_url.into();
        if !url.is_empty() && !url.ends_with('/') {
            url.push('/');
        }
        Self {
            share_private_media,
            server_url: url,
            media: HashMap::new(),
            albums: HashMap::new(),
            album_public_track_counts: HashMap::new(),
        }
    }

    /// Retrieve a media item by ID, enforcing `share_private_media`.
    pub fn get_media(&self, id: i64) -> VlcResult<&VlcMlMedia> {
        let media = self
            .media
            .get(&id)
            .ok_or_else(|| VlcError::NotFound(format!("Unknown element: media {id}")))?;
        if !self.share_private_media && !media.b_is_public {
            return Err(VlcError::InvalidArg("Private element".to_string()));
        }
        Ok(media)
    }

    /// Retrieve an album by ID, enforcing `share_private_media` when public tracks are tracked.
    pub fn get_album(&self, id: i64) -> VlcResult<&VlcMlAlbum> {
        let album = self
            .albums
            .get(&id)
            .ok_or_else(|| VlcError::NotFound(format!("Unknown element: album {id}")))?;
        if !self.share_private_media {
            let public_count = self
                .album_public_track_counts
                .get(&id)
                .copied()
                .unwrap_or_else(|| {
                    self.media
                        .values()
                        .filter(|m| {
                            m.i_subtype == VlcMlMediaSubtype::AlbumTrack
                                && m.album_track.i_album_id == id
                                && m.b_is_public
                        })
                        .count()
                });
            if public_count == 0 {
                return Err(VlcError::InvalidArg("Private element".to_string()));
            }
        }
        Ok(album)
    }
}

/// MIME type pair (`utils::MimeType`).
#[derive(Debug, Clone, Eq, PartialEq)]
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

/// Extract file extension (substring after the last `'.'`), matching `utils::file_extension`.
pub fn file_extension(file: &str) -> String {
    match file.rfind('.') {
        Some(pos) => file[pos + 1..].to_string(),
        None => String::new(),
    }
}

/// Map a media type and file extension to a UPnP/DLNA MIME type (`utils::get_mimetype`).
pub fn get_mimetype(media_type: VlcMlMediaType, ext: &str) -> MimeType {
    let mime_end = match ext {
        "ts" | "mp3" => "mpeg",
        other => other,
    };
    match media_type {
        VlcMlMediaType::Audio => MimeType::new("audio", mime_end),
        VlcMlMediaType::Unknown | VlcMlMediaType::Video => MimeType::new("video", mime_end),
    }
}

/// Build `DLNA.ORG_PN=...;DLNA.ORG_OP=...;DLNA.ORG_CI=...;DLNA.ORG_FLAGS=...` protocol info
/// matching `utils::http::get_dlna_extra_protocol_info` and `dlna_write_protocol_info`.
pub fn get_dlna_extra_protocol_info(mime: &MimeType) -> String {
    let profile_name = match mime.media_type.as_str() {
        "audio" => DEFAULT_AUDIO_PROFILE_NAME,
        "image" => DEFAULT_IMAGE_PROFILE_NAME,
        _ => DEFAULT_VIDEO_PROFILE_NAME,
    };
    let flags: u32 = DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE
        | DLNA_ORG_FLAG_BACKGROUND_TRANSFER_MODE
        | DLNA_ORG_FLAG_CONNECTION_STALL
        | DLNA_ORG_FLAG_DLNA_V15;
    let op: u8 = DLNA_ORG_OPERATION_RANGE;
    let ci: u8 = DlnaOrgConversion::None as u8;

    let mut out = String::new();
    let _ = write!(
        out,
        "http-get:*:{}:DLNA.ORG_PN={};DLNA.ORG_OP={:02x};DLNA.ORG_CI={};DLNA.ORG_FLAGS={:08x}{:024x}",
        mime.combine(),
        profile_name,
        op,
        ci,
        flags,
        0u8,
    );
    out
}

/// Filter media tracks by track type (`utils::get_media_tracks`).
pub fn get_media_tracks(media: &VlcMlMedia, track_type: VlcMlTrackType) -> Vec<&VlcMlMediaTrack> {
    media
        .tracks
        .iter()
        .filter(|t| t.i_type == track_type)
        .collect()
}

/// Filter media files by file type (`utils::get_media_files`).
pub fn get_media_files(media: &VlcMlMedia, file_type: VlcMlFileType) -> Vec<&VlcMlFile> {
    media
        .files
        .iter()
        .filter(|f| f.i_type == file_type)
        .collect()
}

/// Compute album thumbnail URL (`utils::album_thumbnail_url`).
pub fn album_thumbnail_url(album: &VlcMlAlbum, server_url: &str) -> String {
    let thumbnail = &album.thumbnails[VlcMlThumbnailSize::Small as usize];
    if thumbnail.i_status != VlcMlThumbnailStatus::Available {
        return String::new();
    }
    let ext = file_extension(&thumbnail.psz_mrl);
    format!(
        "{server_url}thumbnail/small/album/{}.{ext}",
        album.i_id
    )
}

/// Compute media thumbnail URL (`utils::thumbnail_url`).
pub fn thumbnail_url(media: &VlcMlMedia, size: VlcMlThumbnailSize, server_url: &str) -> String {
    let s_size = match size {
        VlcMlThumbnailSize::Small => "small",
        VlcMlThumbnailSize::Banner => "banner",
    };
    let thumbnail = &media.thumbnails[size as usize];
    let ext = file_extension(&thumbnail.psz_mrl);
    format!(
        "{server_url}thumbnail/{s_size}/media/{}.{ext}",
        media.i_id
    )
}

/// Format a millisecond duration as `HH:MM:SS` matching `duration_to_string("%H:%M:%S", ...)`
/// without host-timezone dependence.
pub fn duration_to_string(fmt: &str, duration_ms: i64) -> String {
    let tick: VlcTick = vlc_tick_from_ms(duration_ms.max(0));
    let total_secs = ms_from_vlc_tick(tick) / 1_000;
    let hours = total_secs / 3_600;
    let minutes = (total_secs % 3_600) / 60;
    let seconds = total_secs % 60;

    if fmt == "%H:%M:%S" {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        fmt.replace("%H", &format!("{hours:02}"))
            .replace("%M", &format!("{minutes:02}"))
            .replace("%S", &format!("{seconds:02}"))
    }
}

/// Pure-Rust XML node mirroring `xml::Node` / `xml::Element` in `xml_wrapper.hpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XmlChild {
    Text(String),
    Element(XmlElement),
}

/// Pure-Rust XML element mirroring `xml::Element`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlChild>,
}

impl XmlElement {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Set or update an XML attribute (`xml::Element::set_attribute`).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| k == &name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Get an attribute value by name.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Append a text node child.
    pub fn add_text(&mut self, text: impl Into<String>) {
        self.children.push(XmlChild::Text(text.into()));
    }

    /// Append a child element (`xml::Element::add_child`).
    pub fn add_child(&mut self, child: XmlElement) {
        self.children.push(XmlChild::Element(child));
    }

    /// Append multiple child elements (`xml::Element::add_children`).
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlElement>,
    {
        for child in children {
            self.add_child(child);
        }
    }

    /// Return the concatenated text children of this element, if any.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let XmlChild::Text(t) = child {
                out.push_str(t);
            }
        }
        out
    }

    /// Iterate over direct child elements with the given tag name.
    pub fn elements_by_name(&self, tag: &str) -> Vec<&XmlElement> {
        self.children
            .iter()
            .filter_map(|c| match c {
                XmlChild::Element(el) if el.name == tag => Some(el),
                _ => None,
            })
            .collect()
    }

    /// Serialize this element (and descendants) into XML text.
    pub fn to_xml_string(&self) -> String {
        let mut out = String::new();
        self.write_xml(&mut out);
        out
    }

    fn write_xml(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attributes {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            push_escaped_xml(out, v);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in &self.children {
            match child {
                XmlChild::Text(text) => push_escaped_xml(out, text),
                XmlChild::Element(el) => el.write_xml(out),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

fn push_escaped_xml(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
}

/// Minimal XML document builder mirroring `xml::Document`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XmlDocument {
    pub entry: Option<XmlElement>,
}

impl XmlDocument {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create_element(&self, name: impl Into<String>) -> XmlElement {
        XmlElement::new(name)
    }

    pub fn create_text_element(&self, name: impl Into<String>, text: impl Into<String>) -> XmlElement {
        let mut el = XmlElement::new(name);
        el.add_text(text);
        el
    }

    pub fn set_entry(&mut self, entry: XmlElement) {
        self.entry = Some(entry);
    }

    pub fn to_xml_string(&self) -> String {
        self.entry
            .as_ref()
            .map(XmlElement::to_xml_string)
            .unwrap_or_default()
    }
}

/// CDS object category (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CdsObjectType {
    Item,
    Container,
}

/// Dynamic extra identifier payload (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional extra ID (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Base CDS object descriptor (`cds::Object` in `Object.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CdsObject {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub object_type: CdsObjectType,
}

impl CdsObject {
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<String>,
        object_type: CdsObjectType,
    ) -> Self {
        Self {
            id,
            parent_id,
            name,
            object_type,
        }
    }

    /// Build a dynamic object ID (`cds::Object::get_dynamic_id`).
    pub fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id.to_string(),
            Some(extra) => {
                if !extra.parent.is_empty() {
                    format!("{}:{}({})", self.id, extra.ml_id, extra.parent)
                } else {
                    format!("{}:{}", self.id, extra.ml_id)
                }
            }
        }
    }

    /// Create the common XML `<item>` or `<container>` element (`cds::Object::create_object_element`).
    pub fn create_object_element(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.object_type {
            CdsObjectType::Item => "item",
            CdsObjectType::Container => "container",
        };
        let mut ret = doc.create_element(tag);
        match extra_id {
            Some(extra) => {
                ret.set_attribute("id", self.get_dynamic_id(extra_id));
                ret.set_attribute("parentID", &extra.parent);
            }
            None => {
                ret.set_attribute("id", self.id.to_string());
                ret.set_attribute("parentID", self.parent_id.to_string());
            }
        }
        if let Some(name) = &self.name {
            ret.add_child(doc.create_text_element("dc:title", name));
        }
        ret.set_attribute("restricted", "1");
        ret
    }
}

/// Build the primary `<res>` element for a media item (`make_resource` in `Item.cpp`).
fn make_resource(
    doc: &XmlDocument,
    media: &VlcMlMedia,
    v_tracks: &[&VlcMlMediaTrack],
    main_files: &[&VlcMlFile],
    ext: &str,
    server_url: &str,
) -> XmlElement {
    let profile_name = "native";
    let url = format!("{server_url}media/{profile_name}/{}.{ext}", media.i_id);

    let mut elem = doc.create_text_element("res", url);
    let media_duration = duration_to_string("%H:%M:%S", media.i_duration);
    elem.set_attribute("duration", media_duration);

    if media.i_type == VlcMlMediaType::Video {
        let resolution = if let Some(vtrack) = v_tracks.first() {
            format!("{}x{}", vtrack.video.i_width, vtrack.video.i_height)
        } else {
            String::new()
        };
        elem.set_attribute("resolution", resolution);
    }

    let mime_type = get_mimetype(media.i_type, ext);
    let protocol_info = get_dlna_extra_protocol_info(&mime_type);
    elem.set_attribute("protocolInfo", protocol_info);

    if let Some(main_file) = main_files.first() {
        elem.set_attribute("size", main_file.i_size.to_string());
    }

    elem
}

/// Populate `<res>` elements for the primary stream, thumbnails, and first subtitle
/// (`dump_resources` in `Item.cpp`).
fn dump_resources(
    dest: &mut XmlElement,
    doc: &XmlDocument,
    media: &VlcMlMedia,
    ext: &str,
    server_url: &str,
) {
    let v_tracks = get_media_tracks(media, VlcMlTrackType::Video);
    let main_files = get_media_files(media, VlcMlFileType::Main);

    dest.add_child(make_resource(
        doc,
        media,
        &v_tracks,
        &main_files,
        ext,
        server_url,
    ));

    // Thumbnails
    for (idx, size) in [VlcMlThumbnailSize::Small, VlcMlThumbnailSize::Banner]
        .into_iter()
        .enumerate()
    {
        let thumbnail = &media.thumbnails[idx];
        if thumbnail.i_status != VlcMlThumbnailStatus::Available {
            continue;
        }
        let url = thumbnail_url(media, size, server_url);
        let mut elem = doc.create_text_element("res", url);
        let mime = MimeType::new("image", "jpeg");
        let protocol_info = get_dlna_extra_protocol_info(&mime);
        elem.set_attribute("protocolInfo", protocol_info);
        dest.add_child(elem);
    }

    // Subtitles: for now we only share the first available subtitle file.
    let subtitles = get_media_files(media, VlcMlFileType::Subtitle);
    if let Some(sub) = subtitles.first() {
        let sub_ext = file_extension(&sub.psz_mrl);
        let url = format!("{server_url}subtitle/{}.{sub_ext}", media.i_id);
        let mut res = doc.create_text_element("res", url);
        res.set_attribute("protocolInfo", format!("http-get:*:text/{sub_ext}:*"));
        dest.add_child(res);
    }
}

/// Dynamic CDS `Item` representing a medialibrary media item (`cds::Item`).
#[derive(Debug, Clone)]
pub struct Item {
    pub base: CdsObject,
    pub medialib: MediaLibraryContext,
}

impl Item {
    /// Construct a `cds::Item` with `parent_id = -1`, `name = None`, `type = Item`.
    pub fn new(id: i64, medialib: MediaLibraryContext) -> Self {
        Self {
            base: CdsObject::new(id, -1, None, CdsObjectType::Item),
            medialib,
        }
    }

    /// Create an XML `<item>` element describing the media referenced by `extra_id`
    /// (`cds::Object::browse_metadata`).
    pub fn browse_metadata(&self, doc: &XmlDocument, extra_id: &ExtraId) -> VlcResult<XmlElement> {
        let mut ret = self.base.create_object_element(doc, extra_id);
        self.dump_metadata(&mut ret, doc, extra_id)?;
        Ok(ret)
    }

    /// Dump metadata for a `VlcMlMedia` into `dest` (`Item::dump_mlobject_metadata`).
    pub fn dump_mlobject_metadata(
        dest: &mut XmlElement,
        doc: &XmlDocument,
        media: &VlcMlMedia,
        ml: &MediaLibraryContext,
    ) {
        let Some(file) = media.files.first() else {
            return;
        };

        let ext = file_extension(&file.psz_mrl);

        let object_class = match media.i_type {
            VlcMlMediaType::Audio => "object.item.audioItem",
            VlcMlMediaType::Video => "object.item.videoItem",
            VlcMlMediaType::Unknown => return,
        };

        let date = format!("{}-01-01", media.i_year);

        dest.add_children([
            doc.create_text_element("upnp:class", object_class),
            doc.create_text_element("dc:title", &media.psz_title),
            doc.create_text_element("dc:date", date),
        ]);

        if media.i_subtype == VlcMlMediaSubtype::AlbumTrack {
            if let Ok(album) = ml.get_album(media.album_track.i_album_id) {
                let album_art_uri = album_thumbnail_url(album, &ml.server_url);
                dest.add_children([
                    doc.create_text_element("upnp:album", &album.psz_title),
                    doc.create_text_element("upnp:artist", &album.psz_artist),
                    doc.create_text_element("upnp:albumArtURI", album_art_uri),
                ]);
            }
        }

        dump_resources(dest, doc, media, &ext, &ml.server_url);
    }

    /// Resolve `extra_id->ml_id` from `medialib` and dump metadata into `dest`
    /// (`Item::dump_metadata`).
    pub fn dump_metadata(
        &self,
        dest: &mut XmlElement,
        doc: &XmlDocument,
        extra_id: &ExtraId,
    ) -> VlcResult<()> {
        let extra = extra_id
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("Item::dump_metadata requires ExtraId".to_string()))?;
        let media = self.medialib.get_media(extra.ml_id)?;
        Self::dump_mlobject_metadata(dest, doc, media, &self.medialib);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_media() -> VlcMlMedia {
        VlcMlMedia {
            i_id: 42,
            i_type: VlcMlMediaType::Video,
            i_subtype: VlcMlMediaSubtype::Movie,
            files: vec![
                VlcMlFile {
                    psz_mrl: "file:///movies/big_buck_bunny.mp4".to_string(),
                    i_size: 123_456_789,
                    i_type: VlcMlFileType::Main,
                    b_present: true,
                    ..Default::default()
                },
                VlcMlFile {
                    psz_mrl: "file:///movies/big_buck_bunny.srt".to_string(),
                    i_size: 4_096,
                    i_type: VlcMlFileType::Subtitle,
                    b_present: true,
                    ..Default::default()
                },
            ],
            tracks: vec![VlcMlMediaTrack {
                i_type: VlcMlTrackType::Video,
                video: VlcMlVideoTrackInfo {
                    i_width: 1920,
                    i_height: 1080,
                    ..Default::default()
                },
                ..Default::default()
            }],
            i_year: 2008,
            i_duration: 596_450, // 00:09:56
            psz_title: "Big Buck Bunny".to_string(),
            thumbnails: [
                VlcMlThumbnail {
                    psz_mrl: "file:///thumbs/42_small.jpg".to_string(),
                    i_status: VlcMlThumbnailStatus::Available,
                },
                VlcMlThumbnail {
                    psz_mrl: String::new(),
                    i_status: VlcMlThumbnailStatus::Missing,
                },
            ],
            b_is_public: true,
            ..Default::default()
        }
    }

    #[test]
    fn duration_and_mimetype_and_protocol_info() {
        assert_eq!(duration_to_string("%H:%M:%S", 0), "00:00:00");
        assert_eq!(duration_to_string("%H:%M:%S", 3_661_000), "01:01:01");
        assert_eq!(duration_to_string("%H:%M:%S", -500), "00:00:00");

        let ts_mime = get_mimetype(VlcMlMediaType::Video, "ts");
        assert_eq!(ts_mime.combine(), "video/mpeg");
        let mp3_mime = get_mimetype(VlcMlMediaType::Audio, "mp3");
        assert_eq!(mp3_mime.combine(), "audio/mpeg");

        let proto = get_dlna_extra_protocol_info(&mp3_mime);
        assert_eq!(
            proto,
            "http-get:*:audio/mpeg:DLNA.ORG_PN=AAC_ISO_320;DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );
    }

    #[test]
    fn video_item_browse_metadata_builds_expected_xml() {
        let mut ml = MediaLibraryContext::new("http://192.168.1.10:8080/", false);
        ml.media.insert(42, sample_video_media());

        let item = Item::new(7, ml);
        let doc = XmlDocument::new();
        let extra = Some(ExtraIdData {
            ml_id: 42,
            parent: "1:0".to_string(),
        });

        let elem = item.browse_metadata(&doc, &extra).expect("browse_metadata succeeds");
        assert_eq!(elem.name, "item");
        assert_eq!(elem.attribute("id"), Some("7:42(1:0)"));
        assert_eq!(elem.attribute("parentID"), Some("1:0"));
        assert_eq!(elem.attribute("restricted"), Some("1"));

        assert_eq!(
            elem.elements_by_name("upnp:class")[0].text_content(),
            "object.item.videoItem"
        );
        assert_eq!(
            elem.elements_by_name("dc:title")[0].text_content(),
            "Big Buck Bunny"
        );
        assert_eq!(
            elem.elements_by_name("dc:date")[0].text_content(),
            "2008-01-01"
        );

        let resources = elem.elements_by_name("res");
        assert_eq!(resources.len(), 3);
        assert_eq!(
            resources[0].text_content(),
            "http://192.168.1.10:8080/media/native/42.mp4"
        );
        assert_eq!(resources[0].attribute("duration"), Some("00:09:56"));
        assert_eq!(resources[0].attribute("resolution"), Some("1920x1080"));
        assert_eq!(resources[0].attribute("size"), Some("123456789"));

        assert_eq!(
            resources[1].text_content(),
            "http://192.168.1.10:8080/thumbnail/small/media/42.jpg"
        );
        assert_eq!(
            resources[2].text_content(),
            "http://192.168.1.10:8080/subtitle/42.srt"
        );
        assert_eq!(
            resources[2].attribute("protocolInfo"),
            Some("http-get:*:text/srt:*")
        );
    }

    #[test]
    fn album_track_includes_album_metadata_and_privacy_filter() {
        let mut ml = MediaLibraryContext::new("http://127.0.0.1:9000", false);
        ml.albums.insert(
            9,
            VlcMlAlbum {
                i_id: 9,
                psz_title: "Kind of Blue".to_string(),
                psz_artist: "Miles Davis".to_string(),
                thumbnails: [
                    VlcMlThumbnail {
                        psz_mrl: "file:///art/9.png".to_string(),
                        i_status: VlcMlThumbnailStatus::Available,
                    },
                    VlcMlThumbnail::default(),
                ],
                ..Default::default()
            },
        );
        ml.media.insert(
            101,
            VlcMlMedia {
                i_id: 101,
                i_type: VlcMlMediaType::Audio,
                i_subtype: VlcMlMediaSubtype::AlbumTrack,
                files: vec![VlcMlFile {
                    psz_mrl: "file:///music/so_what.mp3".to_string(),
                    i_size: 8_000_000,
                    i_type: VlcMlFileType::Main,
                    ..Default::default()
                }],
                i_year: 1959,
                i_duration: 562_000,
                psz_title: "So What".to_string(),
                b_is_public: true,
                album_track: VlcMlAlbumTrack {
                    i_album_id: 9,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        ml.media.insert(
            102,
            VlcMlMedia {
                i_id: 102,
                i_type: VlcMlMediaType::Audio,
                b_is_public: false,
                ..Default::default()
            },
        );

        let item = Item::new(2, ml);
        let doc = XmlDocument::new();

        let elem = item
            .browse_metadata(
                &doc,
                &Some(ExtraIdData {
                    ml_id: 101,
                    parent: String::new(),
                }),
            )
            .expect("public album track succeeds");
        assert_eq!(elem.attribute("id"), Some("2:101"));
        assert_eq!(
            elem.elements_by_name("upnp:album")[0].text_content(),
            "Kind of Blue"
        );
        assert_eq!(
            elem.elements_by_name("upnp:artist")[0].text_content(),
            "Miles Davis"
        );
        assert_eq!(
            elem.elements_by_name("upnp:albumArtURI")[0].text_content(),
            "http://127.0.0.1:9000/thumbnail/small/album/9.png"
        );

        let priv_err = item.browse_metadata(
            &doc,
            &Some(ExtraIdData {
                ml_id: 102,
                parent: String::new(),
            }),
        );
        assert!(matches!(priv_err, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn empty_files_or_unknown_type_dumps_no_metadata() {
        let ml = MediaLibraryContext::new("http://localhost:8080/", true);
        let doc = XmlDocument::new();

        let mut dest = doc.create_element("item");
        let no_files = VlcMlMedia {
            i_id: 1,
            i_type: VlcMlMediaType::Audio,
            ..Default::default()
        };
        Item::dump_mlobject_metadata(&mut dest, &doc, &no_files, &ml);
        assert!(dest.children.is_empty());

        let unknown_type = VlcMlMedia {
            i_id: 2,
            i_type: VlcMlMediaType::Unknown,
            files: vec![VlcMlFile {
                psz_mrl: "file:///misc/data.bin".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        Item::dump_mlobject_metadata(&mut dest, &doc, &unknown_type, &ml);
        assert!(dest.children.is_empty());
    }
}
