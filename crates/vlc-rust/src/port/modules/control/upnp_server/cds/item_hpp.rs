//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/Item.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/control/upnp_server/cds/Item.hpp` (and paired `cds::Object` /
//!   `ml::MediaLibraryContext` interface contracts)
//! - Copyright © 2024 VLC authors and VideoLAN (Alaric Senat <alaric@videolabs.io>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! `cds::Item` is a dynamic UPnP Content Directory Service (CDS) object representing a
//! medialibrary media item. A single `Item` instance can represent arbitrary medialibrary
//! media entries by receiving the target medialibrary ID in its `ExtraId`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// XML DOM node used by the UPnP CDS metadata serializer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// XML DOM element mirroring `xml::Element`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
}

impl XmlElement {
    /// Creates an empty XML element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Creates an XML element containing a single text node child.
    pub fn with_text(name: impl Into<String>, text: impl Into<String>) -> Self {
        let mut elem = Self::new(name);
        elem.add_node(XmlNode::Text(text.into()));
        elem
    }

    /// Sets or updates an attribute on this XML element.
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| *k == name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Returns the value of an attribute by name, if present.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Appends a child XML node.
    pub fn add_node(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Appends a child XML element.
    pub fn add_child(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Appends multiple child XML elements in order.
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlElement>,
    {
        for child in children {
            self.add_child(child);
        }
    }

    /// Returns the first child element matching `tag_name`, if any.
    pub fn first_child(&self, tag_name: &str) -> Option<&XmlElement> {
        self.children.iter().find_map(|node| match node {
            XmlNode::Element(el) if el.name == tag_name => Some(el),
            _ => None,
        })
    }

    /// Returns all child elements matching `tag_name`.
    pub fn children_named<'a>(&'a self, tag_name: &'a str) -> impl Iterator<Item = &'a XmlElement> {
        self.children.iter().filter_map(move |node| match node {
            XmlNode::Element(el) if el.name == tag_name => Some(el),
            _ => None,
        })
    }

    /// Returns concatenated direct text content of this element.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for node in &self.children {
            if let XmlNode::Text(t) = node {
                out.push_str(t);
            }
        }
        out
    }

    /// Serializes this element and its descendants into escaped XML.
    pub fn to_xml(&self) -> String {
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
            push_xml_escaped(out, v, true);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in &self.children {
            match child {
                XmlNode::Text(text) => push_xml_escaped(out, text, false),
                XmlNode::Element(el) => el.write_xml(out),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

impl fmt::Display for XmlElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_xml())
    }
}

fn push_xml_escaped(out: &mut String, s: &str, escape_quotes: bool) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if escape_quotes => out.push_str("&quot;"),
            '\'' if escape_quotes => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

/// CDS object discriminator (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    Item,
    Container,
}

/// Dynamic medialibrary identifier payload (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

impl ExtraIdData {
    pub fn new(ml_id: i64, parent: impl Into<String>) -> Self {
        Self {
            ml_id,
            parent: parent.into(),
        }
    }
}

/// Optional dynamic extra identifier (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Base CDS object state mirroring `cds::Object`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Object {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub object_type: ObjectType,
}

impl Object {
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<String>,
        object_type: ObjectType,
    ) -> Self {
        Self {
            id,
            parent_id,
            name,
            object_type,
        }
    }

    /// Builds a dynamic object ID from `extra_id` (`"<id>:<ml_id>"` or `"<id>:<ml_id>(<parent>)"`).
    pub fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        let Some(extra) = extra_id else {
            return self.id.to_string();
        };
        if extra.parent.is_empty() {
            format!("{}:{}", self.id, extra.ml_id)
        } else {
            format!("{}:{}({})", self.id, extra.ml_id, extra.parent)
        }
    }

    /// Creates the common XML element skeleton for a CDS object (`<item>` or `<container>`).
    pub fn create_object_element(&self, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.object_type {
            ObjectType::Item => "item",
            ObjectType::Container => "container",
        };
        let mut elem = XmlElement::new(tag);

        if let Some(extra) = extra_id {
            elem.set_attribute("id", self.get_dynamic_id(extra_id));
            elem.set_attribute("parentID", extra.parent.as_str());
        } else {
            elem.set_attribute("id", self.id.to_string());
            elem.set_attribute("parentID", self.parent_id.to_string());
        }

        if let Some(name) = &self.name {
            elem.add_child(XmlElement::with_text("dc:title", name.as_str()));
        }
        elem.set_attribute("restricted", "1");
        elem
    }
}

/// Polymorphic UPnP CDS object behavior mirroring `cds::Object` virtual interface.
pub trait CdsObject {
    fn base(&self) -> &Object;

    /// Populates specialization-specific UPnP metadata into `dest`.
    fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId) -> VlcResult<()>;

    /// Builds and populates a complete `<item>` or `<container>` XML element.
    fn browse_metadata(&self, extra_id: &ExtraId) -> VlcResult<XmlElement> {
        let mut elem = self.base().create_object_element(extra_id);
        self.dump_metadata(&mut elem, extra_id)?;
        Ok(elem)
    }
}

/// Media type classification matching `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Stream,
}

/// Media subtype classification matching `vlc_ml_media_subtype_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Medialibrary file role matching `vlc_ml_file_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlFileType {
    #[default]
    Unknown,
    Main,
    Disc,
    Subtitle,
    Soundtrack,
    Playlist,
}

/// Medialibrary track category matching `vlc_ml_track_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlTrackType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Thumbnail availability status matching `vlc_ml_thumbnail_status_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// Thumbnail slot size matching `vlc_ml_thumbnail_size_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlThumbnailSize {
    #[default]
    Thumbnail = 0,
    Banner = 1,
}

/// File entry attached to a medialibrary media (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlFile {
    pub mrl: String,
    pub file_type: VlcMlFileType,
    pub size: u64,
    pub is_external: bool,
}

/// Elementary stream track metadata (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlTrack {
    pub track_type: VlcMlTrackType,
    pub width: u32,
    pub height: u32,
}

/// Thumbnail entry (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlThumbnail {
    pub size_type: VlcMlThumbnailSize,
    pub status: VlcMlThumbnailStatus,
    pub mrl: String,
}

/// Album-track association (`vlc_ml_album_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbumTrack {
    pub album_id: i64,
    pub artist_id: i64,
    pub disc_nb: u32,
    pub track_nb: u32,
}

/// Album metadata (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlAlbum {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub nb_tracks: u32,
    pub nb_discs: u32,
    pub duration_ms: i64,
    pub thumbnails: Vec<VlcMlThumbnail>,
}

/// Media item metadata (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub title: String,
    pub year: i32,
    pub duration_ms: i64,
    pub is_public: bool,
    pub files: Vec<VlcMlFile>,
    pub tracks: Vec<VlcMlTrack>,
    pub thumbnails: Vec<VlcMlThumbnail>,
    pub album_track: Option<VlcMlAlbumTrack>,
}

impl VlcMlMedia {
    /// Returns the media duration converted to VLC microsecond ticks.
    pub fn duration_ticks(&self) -> VlcTick {
        if self.duration_ms <= 0 {
            0
        } else {
            vlc_tick_from_ms(self.duration_ms)
        }
    }
}

/// Medialibrary context passed into CDS objects (`ml::MediaLibraryContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryContext {
    pub share_private_media: bool,
    pub server_url: String,
    pub media: HashMap<i64, VlcMlMedia>,
    pub albums: HashMap<i64, VlcMlAlbum>,
}

impl Default for MediaLibraryContext {
    fn default() -> Self {
        Self::new(false)
    }
}

impl MediaLibraryContext {
    /// Creates a new medialibrary context with the default UPnP server base URL.
    pub fn new(share_private_media: bool) -> Self {
        Self {
            share_private_media,
            server_url: String::from("http://127.0.0.1:8080/"),
            media: HashMap::new(),
            albums: HashMap::new(),
        }
    }

    /// Sets the base URL used for generated media, thumbnail, and subtitle `<res>` links.
    pub fn with_server_url(mut self, url: impl Into<String>) -> Self {
        let mut normalized = url.into();
        if !normalized.ends_with('/') {
            normalized.push('/');
        }
        self.server_url = normalized;
        self
    }

    /// Registers a media item in the context.
    pub fn insert_media(&mut self, media: VlcMlMedia) {
        self.media.insert(media.id, media);
    }

    /// Registers an album in the context.
    pub fn insert_album(&mut self, album: VlcMlAlbum) {
        self.albums.insert(album.id, album);
    }

    /// Resolves a media item by ID, enforcing `share_private_media` access rules.
    pub fn get_media(&self, id: i64) -> VlcResult<&VlcMlMedia> {
        let media = self
            .media
            .get(&id)
            .ok_or_else(|| VlcError::NotFound(format!("Unknown medialibrary media {id}")))?;
        if !self.share_private_media && !media.is_public {
            return Err(VlcError::Unsupported(String::from("Private element")));
        }
        Ok(media)
    }

    /// Resolves an album by ID, enforcing `share_private_media` when public tracks are tracked.
    pub fn get_album(&self, id: i64) -> VlcResult<&VlcMlAlbum> {
        let album = self
            .albums
            .get(&id)
            .ok_or_else(|| VlcError::NotFound(format!("Unknown medialibrary album {id}")))?;
        if !self.share_private_media {
            let has_tracks_for_album = self
                .media
                .values()
                .any(|m| m.album_track.is_some_and(|at| at.album_id == id));
            let has_public_track = self.media.values().any(|m| {
                m.is_public && m.album_track.is_some_and(|at| at.album_id == id)
            });
            if has_tracks_for_album && !has_public_track {
                return Err(VlcError::Unsupported(String::from("Private element")));
            }
        }
        Ok(album)
    }
}

/// Dynamic CDS object representing a medialibrary media item (`cds::Item`).
///
/// Mirrors `modules/control/upnp_server/cds/Item.hpp`:
/// - `Item(const int64_t id, const ml::MediaLibraryContext &) noexcept;`
/// - `void dump_metadata(xml::Element &, const Object::ExtraId &) const final;`
/// - `static void dump_mlobject_metadata(xml::Element &, const vlc_ml_media_t &, const ml::MediaLibraryContext &);`
#[derive(Debug, Clone)]
pub struct Item<'a> {
    base: Object,
    medialib: &'a MediaLibraryContext,
}

impl<'a> Item<'a> {
    /// Constructs a new CDS `Item` with `parent_id = -1`, `name = None`, and `ObjectType::Item`.
    pub fn new(id: i64, medialib: &'a MediaLibraryContext) -> Self {
        Self {
            base: Object::new(id, -1, None, ObjectType::Item),
            medialib,
        }
    }

    /// Returns the static CDS object ID assigned to this `Item` instance.
    pub fn id(&self) -> i64 {
        self.base.id
    }

    /// Returns the borrowed medialibrary context.
    pub fn medialib(&self) -> &'a MediaLibraryContext {
        self.medialib
    }

    /// Dumps UPnP metadata for the media referenced by `extra_id->ml_id` into `dest`.
    pub fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId) -> VlcResult<()> {
        let extra = extra_id.as_ref().ok_or_else(|| {
            VlcError::InvalidArg(String::from("cds::Item requires ExtraId with ml_id"))
        })?;
        let media = self.medialib.get_media(extra.ml_id)?;
        Self::dump_mlobject_metadata(dest, media, self.medialib)
    }

    /// Serializes UPnP DIDL-Lite metadata and `<res>` entries for `media` into `dest`.
    pub fn dump_mlobject_metadata(
        dest: &mut XmlElement,
        media: &VlcMlMedia,
        ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        let Some(first_file) = media.files.first() else {
            return Ok(());
        };

        let object_class = match media.media_type {
            VlcMlMediaType::Audio => "object.item.audioItem",
            VlcMlMediaType::Video => "object.item.videoItem",
            VlcMlMediaType::Unknown | VlcMlMediaType::Stream => return Ok(()),
        };

        let file_ext = file_extension(&first_file.mrl);
        let date = format!("{}-01-01", media.year);

        dest.add_children([
            XmlElement::with_text("upnp:class", object_class),
            XmlElement::with_text("dc:title", media.title.as_str()),
            XmlElement::with_text("dc:date", date),
        ]);

        if media.subtype == VlcMlMediaSubtype::AlbumTrack {
            if let Some(album_track) = media.album_track {
                if let Ok(album) = ml.get_album(album_track.album_id) {
                    let album_thumbnail_url =
                        format!("{}album/thumbnail/{}", ml.server_url, album.id);
                    dest.add_children([
                        XmlElement::with_text("upnp:album", album.title.as_str()),
                        XmlElement::with_text("upnp:artist", album.artist.as_str()),
                        XmlElement::with_text("upnp:albumArtURI", album_thumbnail_url),
                    ]);
                }
            }
        }

        dump_resources(dest, media, ml, file_ext);
        Ok(())
    }
}

impl CdsObject for Item<'_> {
    fn base(&self) -> &Object {
        &self.base
    }

    fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId) -> VlcResult<()> {
        Item::dump_metadata(self, dest, extra_id)
    }
}

fn dump_resources(
    dest: &mut XmlElement,
    media: &VlcMlMedia,
    ml: &MediaLibraryContext,
    file_ext: &str,
) {
    let v_tracks: Vec<&VlcMlTrack> = media
        .tracks
        .iter()
        .filter(|t| t.track_type == VlcMlTrackType::Video)
        .collect();
    let main_files: Vec<&VlcMlFile> = media
        .files
        .iter()
        .filter(|f| f.file_type == VlcMlFileType::Main)
        .collect();

    dest.add_child(make_resource(
        ml,
        media,
        &v_tracks,
        &main_files,
        file_ext,
    ));

    for thumb in &media.thumbnails {
        if thumb.status != VlcMlThumbnailStatus::Available {
            continue;
        }
        let thumb_ext = file_extension(&thumb.mrl);
        let size_idx = thumb.size_type as usize;
        let url = if thumb_ext.is_empty() {
            format!("{}thumbnail/{}/{}", ml.server_url, media.id, size_idx)
        } else {
            format!(
                "{}thumbnail/{}/{}.{}",
                ml.server_url, media.id, size_idx, thumb_ext
            )
        };
        let mut elem = XmlElement::with_text("res", url);
        elem.set_attribute(
            "protocolInfo",
            dlna_extra_protocol_info("image", "jpeg"),
        );
        dest.add_child(elem);
    }

    if let Some(sub) = media
        .files
        .iter()
        .find(|f| f.file_type == VlcMlFileType::Subtitle)
    {
        let sub_ext = file_extension(&sub.mrl);
        let url = if sub_ext.is_empty() {
            format!("{}subtitle/{}", ml.server_url, media.id)
        } else {
            format!("{}subtitle/{}.{}", ml.server_url, media.id, sub_ext)
        };
        let mut res = XmlElement::with_text("res", url);
        res.set_attribute("protocolInfo", format!("http-get:*:text/{sub_ext}:*"));
        dest.add_child(res);
    }
}

fn make_resource(
    ml: &MediaLibraryContext,
    media: &VlcMlMedia,
    v_tracks: &[&VlcMlTrack],
    main_files: &[&VlcMlFile],
    file_ext: &str,
) -> XmlElement {
    let profile_name = "native";
    let url = if file_ext.is_empty() {
        format!("{}media/{}/{}", ml.server_url, profile_name, media.id)
    } else {
        format!(
            "{}media/{}/{}.{}",
            ml.server_url, profile_name, media.id, file_ext
        )
    };

    let mut elem = XmlElement::with_text("res", url);
    elem.set_attribute("duration", format_duration_hms(media.duration_ticks()));

    if media.media_type == VlcMlMediaType::Video {
        let resolution = if let Some(vtrack) = v_tracks.first() {
            format!("{}x{}", vtrack.width, vtrack.height)
        } else {
            String::new()
        };
        elem.set_attribute("resolution", resolution);
    }

    let (mime_type, mime_subtype) = infer_mimetype(media.media_type, file_ext);
    elem.set_attribute(
        "protocolInfo",
        dlna_extra_protocol_info(mime_type, mime_subtype),
    );

    if let Some(main_file) = main_files.first() {
        elem.set_attribute("size", main_file.size.to_string());
    }

    elem
}

fn format_duration_hms(ticks: VlcTick) -> String {
    let total_secs = ms_from_vlc_tick(ticks).max(0) / 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

fn file_extension(mrl: &str) -> &str {
    let path = mrl.split(['?', '#']).next().unwrap_or(mrl);
    let file_name = path.rsplit('/').next().unwrap_or(path);
    match file_name.rsplit_once('.') {
        Some((_, ext)) => ext,
        None => "",
    }
}

fn infer_mimetype(media_type: VlcMlMediaType, ext: &str) -> (&'static str, &'static str) {
    let lower = ext.to_ascii_lowercase();
    match media_type {
        VlcMlMediaType::Video => match lower.as_str() {
            "mp4" | "m4v" => ("video", "mp4"),
            "mkv" => ("video", "x-matroska"),
            "webm" => ("video", "webm"),
            "avi" => ("video", "x-msvideo"),
            "ts" | "m2ts" => ("video", "mp2t"),
            _ => ("video", "octet-stream"),
        },
        VlcMlMediaType::Audio => match lower.as_str() {
            "mp3" => ("audio", "mpeg"),
            "flac" => ("audio", "flac"),
            "ogg" | "opus" => ("audio", "ogg"),
            "m4a" | "aac" => ("audio", "mp4"),
            "wav" => ("audio", "wav"),
            _ => ("audio", "octet-stream"),
        },
        VlcMlMediaType::Unknown | VlcMlMediaType::Stream => ("application", "octet-stream"),
    }
}

fn dlna_extra_protocol_info(mime_type: &str, mime_subtype: &str) -> String {
    format!("http-get:*:{mime_type}/{mime_subtype}:DLNA.ORG_OP=01;DLNA.ORG_CI=0")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_media() -> VlcMlMedia {
        VlcMlMedia {
            id: 42,
            media_type: VlcMlMediaType::Video,
            subtype: VlcMlMediaSubtype::Movie,
            title: String::from("Big Buck Bunny"),
            year: 2008,
            duration_ms: 596_000,
            is_public: true,
            files: vec![
                VlcMlFile {
                    mrl: String::from("file:///media/bunny.mp4"),
                    file_type: VlcMlFileType::Main,
                    size: 123_456_789,
                    is_external: false,
                },
                VlcMlFile {
                    mrl: String::from("file:///media/bunny.srt"),
                    file_type: VlcMlFileType::Subtitle,
                    size: 4_096,
                    is_external: true,
                },
            ],
            tracks: vec![VlcMlTrack {
                track_type: VlcMlTrackType::Video,
                width: 1920,
                height: 1080,
            }],
            thumbnails: vec![VlcMlThumbnail {
                size_type: VlcMlThumbnailSize::Thumbnail,
                status: VlcMlThumbnailStatus::Available,
                mrl: String::from("file:///thumbs/42.jpg"),
            }],
            album_track: None,
        }
    }

    #[test]
    fn item_construction_and_dynamic_id() {
        let ml = MediaLibraryContext::new(false);
        let item = Item::new(7, &ml);

        assert_eq!(item.id(), 7);
        assert_eq!(item.base().parent_id, -1);
        assert_eq!(item.base().name, None);
        assert_eq!(item.base().object_type, ObjectType::Item);

        assert_eq!(item.base().get_dynamic_id(&None), "7");
        assert_eq!(
            item.base().get_dynamic_id(&Some(ExtraIdData::new(42, ""))),
            "7:42"
        );
        assert_eq!(
            item.base()
                .get_dynamic_id(&Some(ExtraIdData::new(42, "1:5"))),
            "7:42(1:5)"
        );
    }

    #[test]
    fn dump_metadata_requires_extra_id_and_enforces_privacy() {
        let mut ml = MediaLibraryContext::new(false);
        let mut private_media = sample_video_media();
        private_media.id = 99;
        private_media.is_public = false;
        ml.insert_media(private_media);

        let item = Item::new(1, &ml);
        let mut elem = item.base().create_object_element(&None);

        assert!(matches!(
            item.dump_metadata(&mut elem, &None),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            item.dump_metadata(&mut elem, &Some(ExtraIdData::new(404, "0"))),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            item.dump_metadata(&mut elem, &Some(ExtraIdData::new(99, "0"))),
            Err(VlcError::Unsupported(_))
        ));

        let mut public_ml = ml.clone();
        public_ml.share_private_media = true;
        let public_item = Item::new(1, &public_ml);
        let browsed = public_item
            .browse_metadata(&Some(ExtraIdData::new(99, "0")))
            .expect("private media shared when flag is enabled");
        assert_eq!(browsed.attribute("id"), Some("1:99(0)"));
        assert_eq!(browsed.attribute("parentID"), Some("0"));
        assert_eq!(browsed.attribute("restricted"), Some("1"));
    }

    #[test]
    fn dump_mlobject_metadata_video_and_resources() {
        let mut ml = MediaLibraryContext::new(false).with_server_url("http://192.168.1.10:8080");
        ml.insert_media(sample_video_media());
        let item = Item::new(3, &ml);

        let elem = item
            .browse_metadata(&Some(ExtraIdData::new(42, "2")))
            .expect("public video metadata should serialize");

        assert_eq!(
            elem.first_child("upnp:class").map(|e| e.text_content()),
            Some(String::from("object.item.videoItem"))
        );
        assert_eq!(
            elem.first_child("dc:title").map(|e| e.text_content()),
            Some(String::from("Big Buck Bunny"))
        );
        assert_eq!(
            elem.first_child("dc:date").map(|e| e.text_content()),
            Some(String::from("2008-01-01"))
        );

        let res: Vec<&XmlElement> = elem.children_named("res").collect();
        assert_eq!(res.len(), 3);
        assert_eq!(
            res[0].text_content(),
            "http://192.168.1.10:8080/media/native/42.mp4"
        );
        assert_eq!(res[0].attribute("duration"), Some("00:09:56"));
        assert_eq!(res[0].attribute("resolution"), Some("1920x1080"));
        assert_eq!(res[0].attribute("size"), Some("123456789"));
        assert_eq!(
            res[0].attribute("protocolInfo"),
            Some("http-get:*:video/mp4:DLNA.ORG_OP=01;DLNA.ORG_CI=0")
        );
        assert_eq!(
            res[1].text_content(),
            "http://192.168.1.10:8080/thumbnail/42/0.jpg"
        );
        assert_eq!(
            res[2].text_content(),
            "http://192.168.1.10:8080/subtitle/42.srt"
        );
        assert_eq!(
            res[2].attribute("protocolInfo"),
            Some("http-get:*:text/srt:*")
        );
    }

    #[test]
    fn dump_mlobject_metadata_album_track_and_xml_escaping() {
        let mut ml = MediaLibraryContext::new(false);
        ml.insert_album(VlcMlAlbum {
            id: 10,
            title: String::from("Rocks & Echoes"),
            artist: String::from("A < B"),
            nb_tracks: 1,
            nb_discs: 1,
            duration_ms: 185_000,
            thumbnails: Vec::new(),
        });
        ml.insert_media(VlcMlMedia {
            id: 55,
            media_type: VlcMlMediaType::Audio,
            subtype: VlcMlMediaSubtype::AlbumTrack,
            title: String::from("Track \"One\""),
            year: 2024,
            duration_ms: 185_000,
            is_public: true,
            files: vec![VlcMlFile {
                mrl: String::from("file:///music/track1.flac"),
                file_type: VlcMlFileType::Main,
                size: 20_000_000,
                is_external: false,
            }],
            tracks: Vec::new(),
            thumbnails: Vec::new(),
            album_track: Some(VlcMlAlbumTrack {
                album_id: 10,
                artist_id: 1,
                disc_nb: 1,
                track_nb: 1,
            }),
        });

        let item = Item::new(4, &ml);
        let elem = item
            .browse_metadata(&Some(ExtraIdData::new(55, "1:10")))
            .expect("album track metadata should serialize");

        assert_eq!(
            elem.first_child("upnp:class").map(|e| e.text_content()),
            Some(String::from("object.item.audioItem"))
        );
        assert_eq!(
            elem.first_child("upnp:album").map(|e| e.text_content()),
            Some(String::from("Rocks & Echoes"))
        );
        assert_eq!(
            elem.first_child("upnp:artist").map(|e| e.text_content()),
            Some(String::from("A < B"))
        );
        assert_eq!(
            elem.first_child("upnp:albumArtURI")
                .map(|e| e.text_content()),
            Some(String::from("http://127.0.0.1:8080/album/thumbnail/10"))
        );

        let xml = elem.to_xml();
        assert!(xml.contains("Rocks &amp; Echoes"));
        assert!(xml.contains("A &lt; B"));
    }
}
