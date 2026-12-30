//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/MLContainer.hpp`.
//!
//! CDS (Content Directory Service) dynamic MediaLibrary container implementation
//! for the VLC UPnP server.
//!
//! Upstream provenance:
//! - Source: `modules/control/upnp_server/cds/MLContainer.hpp` (~174 LOC)
//! - Copyright © 2024 VLC authors and VideoLAN (Author: Alaric Senat)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

/// UPnP CDS object class for a generic container (`object.container`).
pub const UPNP_CLASS_CONTAINER: &str = "object.container";
/// UPnP CDS object class for a playlist container.
pub const UPNP_CLASS_PLAYLIST: &str = "object.container.playlistContainer";
/// UPnP CDS object class for a music album container.
pub const UPNP_CLASS_ALBUM: &str = "object.container.album.musicAlbum";
/// UPnP CDS object class for a music artist container.
pub const UPNP_CLASS_ARTIST: &str = "object.container.person.musicArtist";
/// UPnP CDS object class for a music genre container.
pub const UPNP_CLASS_GENRE: &str = "object.container.genre.musicGenre";
/// UPnP CDS object class for an audio item.
pub const UPNP_CLASS_AUDIO_ITEM: &str = "object.item.audioItem";
/// UPnP CDS object class for a video item.
pub const UPNP_CLASS_VIDEO_ITEM: &str = "object.item.videoItem";

/// Lightweight XML element representation matching `xml::Element` / `xml::Document`
/// operations used by the UPnP CDS layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub text: Option<String>,
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    /// Creates an empty XML element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            text: None,
            children: Vec::new(),
        }
    }

    /// Creates an XML element containing a single text node.
    pub fn with_text(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            text: Some(text.into()),
            children: Vec::new(),
        }
    }

    /// Sets or updates an attribute on this element.
    pub fn set_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| k == &key) {
            *existing = value;
        } else {
            self.attributes.push((key, value));
        }
    }

    /// Returns an attribute value by name, if present.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Appends a single child element.
    pub fn add_child(&mut self, child: XmlElement) {
        self.children.push(child);
    }

    /// Appends multiple child elements in order.
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlElement>,
    {
        self.children.extend(children);
    }

    /// Returns the first child element matching `tag_name`.
    pub fn child(&self, tag_name: &str) -> Option<&XmlElement> {
        self.children.iter().find(|c| c.name == tag_name)
    }

    /// Serializes this element and its subtree into escaped XML.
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
            push_xml_escaped(out, v, true);
            out.push('"');
        }
        if self.text.is_none() && self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        if let Some(t) = &self.text {
            push_xml_escaped(out, t, false);
        }
        for child in &self.children {
            child.write_xml(out);
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

fn push_xml_escaped(out: &mut String, input: &str, escape_quotes: bool) {
    for ch in input.chars() {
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

/// CDS Object kind (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CdsObjectType {
    Item,
    Container,
}

/// Dynamic identifier payload (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional dynamic identifier (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Browse pagination parameters (`cds::Container::BrowseParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BrowseParams {
    pub offset: u32,
    pub requested: u32,
}

impl BrowseParams {
    /// Converts browse parameters to MediaLibrary query parameters.
    pub fn to_query_params(self, public_only: bool) -> MlQueryParams {
        MlQueryParams {
            nb_results: self.requested,
            offset: self.offset,
            public_only,
        }
    }
}

/// Browse result counts (`cds::Container::BrowseStats`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BrowseStats {
    pub result_count: usize,
    pub total_matches: usize,
}

/// MediaLibrary query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlQueryParams {
    pub nb_results: u32,
    pub offset: u32,
    pub public_only: bool,
}

/// MediaLibrary runtime context (`ml::MediaLibraryContext`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryContext {
    pub server_url: String,
    pub share_private_media: bool,
}

impl Default for MediaLibraryContext {
    fn default() -> Self {
        Self {
            server_url: "http://127.0.0.1:8080/".to_owned(),
            share_private_media: false,
        }
    }
}

/// MediaLibrary thumbnail status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing,
    Available,
    Failure,
    PersistentFailure,
    Crash,
}

/// MediaLibrary thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub status: MlThumbnailStatus,
    pub mrl: String,
}

/// MediaLibrary media type (`vlc_ml_media_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// MediaLibrary media subtype (`vlc_ml_media_subtype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlMediaSubtype {
    #[default]
    Unknown,
    AlbumTrack,
    ShowEpisode,
    Movie,
}

/// MediaLibrary media file (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlFile {
    pub mrl: String,
    pub size: u64,
    pub is_main: bool,
    pub is_subtitle: bool,
}

/// MediaLibrary media track (`vlc_ml_media_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlMediaTrack {
    pub category: EsCategory,
    pub width: u32,
    pub height: u32,
}

/// MediaLibrary media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlMedia {
    pub id: i64,
    pub media_type: MlMediaType,
    pub subtype: MlMediaSubtype,
    pub title: String,
    pub year: u32,
    pub duration_ms: i64,
    pub is_public: bool,
    pub album_title: Option<String>,
    pub album_artist: Option<String>,
    pub album_thumbnail_url: Option<String>,
    pub files: Vec<MlFile>,
    pub tracks: Vec<MlMediaTrack>,
    pub thumbnails: Vec<MlThumbnail>,
}

/// MediaLibrary playlist (`vlc_ml_playlist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlPlaylist {
    pub id: i64,
    pub name: String,
    pub nb_present_media: u32,
}

/// MediaLibrary album (`vlc_ml_album_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlAlbum {
    pub id: i64,
    pub title: String,
    pub summary: String,
    pub artist: String,
    pub nb_tracks: u32,
    pub small_thumbnail: Option<MlThumbnail>,
}

/// MediaLibrary artist (`vlc_ml_artist_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlArtist {
    pub id: i64,
    pub name: String,
    pub nb_album: u32,
}

/// MediaLibrary genre (`vlc_ml_genre_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlGenre {
    pub id: i64,
    pub name: String,
    pub nb_tracks: u32,
}

/// MediaLibrary folder (`vlc_ml_folder_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlFolder {
    pub id: i64,
    pub mrl: String,
    pub banned: bool,
}

/// Base CDS Object trait (`cds::Object`).
pub trait CdsObject {
    fn id(&self) -> i64;
    fn parent_id(&self) -> i64;
    fn name(&self) -> Option<&str>;
    fn object_type(&self) -> CdsObjectType;

    /// Builds a dynamic object ID string based on `extra_id`.
    fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id().to_string(),
            Some(extra) => {
                if extra.parent.is_empty() {
                    format!("{}:{}", self.id(), extra.ml_id)
                } else {
                    format!("{}:{}({})", self.id(), extra.ml_id, extra.parent)
                }
            }
        }
    }

    /// Creates the common XML element representation of a CDS object.
    fn create_object_element(&self, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.object_type() {
            CdsObjectType::Item => "item",
            CdsObjectType::Container => "container",
        };
        let mut elem = XmlElement::new(tag);

        if let Some(extra) = extra_id {
            elem.set_attribute("id", self.get_dynamic_id(extra_id));
            elem.set_attribute("parentID", extra.parent.clone());
        } else {
            elem.set_attribute("id", self.id().to_string());
            elem.set_attribute("parentID", self.parent_id().to_string());
        }

        if let Some(name) = self.name() {
            elem.add_child(XmlElement::with_text("dc:title", name));
        }
        elem.set_attribute("restricted", "1");
        elem
    }

    /// Dumps object-specialization-specific metadata into `dest`.
    fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId) -> VlcResult<()>;

    /// Creates and populates the full XML element for this object.
    fn browse_metadata(&self, extra_id: &ExtraId) -> VlcResult<XmlElement> {
        let mut elem = self.create_object_element(extra_id);
        self.dump_metadata(&mut elem, extra_id)?;
        Ok(elem)
    }
}

/// CDS Container trait (`cds::Container`).
pub trait CdsContainer: CdsObject {
    /// Enumerates direct children and writes them into `dest`.
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra_id: &ExtraId,
    ) -> VlcResult<BrowseStats>;
}

/// Trait implemented by MediaLibrary objects whose metadata can be serialized
/// by [`MLContainer`], mirroring the overloaded `dump_mlobject_metadata`
/// methods in `MLContainer.hpp`.
pub trait MlDumpable {
    /// Returns the MediaLibrary object identifier (`i_id`).
    fn ml_id(&self) -> i64;

    /// Serializes MediaLibrary object metadata into `dest`.
    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        ml: &MediaLibraryContext,
    ) -> VlcResult<()>;
}

/// MediaLibrary query/access helper trait (`MLHelper` template parameter).
pub trait MlHelper {
    type Item: MlDumpable;

    /// Retrieves a single object by MediaLibrary ID.
    fn get(&self, ml: &MediaLibraryContext, id: i64) -> VlcResult<Self::Item>;

    /// Counts matching objects, optionally scoped to `parent_ml_id`.
    fn count(&self, ml: &MediaLibraryContext, parent_ml_id: Option<i64>) -> usize;

    /// Lists paginated objects, optionally scoped to `parent_ml_id`.
    fn list(
        &self,
        ml: &MediaLibraryContext,
        params: &MlQueryParams,
        parent_ml_id: Option<i64>,
    ) -> Vec<Self::Item>;
}

/// Extracts the file extension (without leading dot) from an MRL or path.
fn file_extension(path: &str) -> &str {
    match path.rsplit_once('.') {
        Some((_, ext)) if !ext.contains('/') && !ext.contains('\\') => ext,
        _ => "",
    }
}

/// Joins a base server URL with a relative path cleanly.
fn join_server_url(server_url: &str, relative: &str) -> String {
    if server_url.ends_with('/') {
        format!("{server_url}{relative}")
    } else {
        format!("{server_url}/{relative}")
    }
}

/// Formats `duration_ms` as `HH:MM:SS` for UPnP `<res duration="...">`.
fn format_duration_hms(duration_ms: i64) -> String {
    let total_secs = duration_ms.max(0) / 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}")
}

/// Builds a DLNA `protocolInfo` attribute for a media item resource.
fn dlna_protocol_info(media_type: MlMediaType, ext: &str) -> String {
    let mime_sub = match ext {
        "ts" | "mp3" => "mpeg",
        other if !other.is_empty() => other,
        _ => "octet-stream",
    };
    let mime_top = match media_type {
        MlMediaType::Audio => "audio",
        MlMediaType::Video | MlMediaType::Unknown => "video",
    };
    format!("http-get:*:{mime_top}/{mime_sub}:DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000")
}

/// Computes `utils::album_thumbnail_url(album)` for an album's small thumbnail.
pub fn album_thumbnail_url(server_url: &str, album: &MlAlbum) -> String {
    let Some(thumb) = &album.small_thumbnail else {
        return String::new();
    };
    if thumb.status != MlThumbnailStatus::Available {
        return String::new();
    }
    let ext = file_extension(&thumb.mrl);
    join_server_url(
        server_url,
        &format!("thumbnail/small/album/{}.{ext}", album.id),
    )
}

/// Pure-Rust equivalent of `vlc_uri2path` for `file://` URIs used by folder metadata.
pub fn vlc_uri2path(uri: &str) -> VlcResult<String> {
    let without_fragment = uri.split('#').next().unwrap_or(uri);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);

    let rest = without_query
        .strip_prefix("file://")
        .ok_or_else(|| VlcError::InvalidArg(format!("not a file URI: {uri}")))?;

    let raw_path = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else if rest == "localhost" {
        "/".to_owned()
    } else if let Some(stripped) = rest.strip_prefix('/') {
        // Handle Windows drive URI form `file:///C:/...` -> `C:/...`
        let bytes = stripped.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            stripped.to_owned()
        } else {
            rest.to_owned()
        }
    } else {
        rest.to_owned()
    };

    percent_decode_utf8(&raw_path)
}

fn percent_decode_utf8(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "truncated percent-encoding in URI".to_owned(),
                ));
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            decoded.push((hi << 4) | lo);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded)
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in decoded URI path".to_owned()))
}

fn hex_val(b: u8) -> VlcResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex digit in URI: {}",
            b as char
        ))),
    }
}

impl MlDumpable for MlMedia {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        if self.files.is_empty() {
            return Ok(());
        }
        let ext = file_extension(&self.files[0].mrl);
        let object_class = match self.media_type {
            MlMediaType::Audio => UPNP_CLASS_AUDIO_ITEM,
            MlMediaType::Video => UPNP_CLASS_VIDEO_ITEM,
            MlMediaType::Unknown => return Ok(()),
        };
        let date = format!("{}-01-01", self.year);

        dest.add_children([
            XmlElement::with_text("upnp:class", object_class),
            XmlElement::with_text("dc:title", &self.title),
            XmlElement::with_text("dc:date", date),
        ]);

        if self.subtype == MlMediaSubtype::AlbumTrack {
            if let Some(title) = &self.album_title {
                dest.add_child(XmlElement::with_text("upnp:album", title));
            }
            if let Some(artist) = &self.album_artist {
                dest.add_child(XmlElement::with_text("upnp:artist", artist));
            }
            if let Some(art_uri) = &self.album_thumbnail_url {
                dest.add_child(XmlElement::with_text("upnp:albumArtURI", art_uri));
            }
        }

        let res_url = join_server_url(
            &ml.server_url,
            &format!("media/native/{}.{ext}", self.id),
        );
        let mut res = XmlElement::with_text("res", res_url);
        res.set_attribute("duration", format_duration_hms(self.duration_ms));
        if self.media_type == MlMediaType::Video {
            let resolution = self
                .tracks
                .iter()
                .find(|t| t.category == EsCategory::Video)
                .map(|t| format!("{}x{}", t.width, t.height))
                .unwrap_or_default();
            res.set_attribute("resolution", resolution);
        }
        res.set_attribute("protocolInfo", dlna_protocol_info(self.media_type, ext));
        if let Some(main_file) = self.files.iter().find(|f| f.is_main) {
            res.set_attribute("size", main_file.size.to_string());
        }
        dest.add_child(res);

        for (idx, thumb) in self.thumbnails.iter().enumerate() {
            if thumb.status != MlThumbnailStatus::Available {
                continue;
            }
            let size_seg = if idx == 0 { "small" } else { "banner" };
            let thumb_ext = file_extension(&thumb.mrl);
            let url = join_server_url(
                &ml.server_url,
                &format!("thumbnail/{size_seg}/media/{}.{thumb_ext}", self.id),
            );
            let mut thumb_res = XmlElement::with_text("res", url);
            thumb_res.set_attribute(
                "protocolInfo",
                "http-get:*:image/jpeg:DLNA.ORG_OP=01;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=01700000000000000000000000000000",
            );
            dest.add_child(thumb_res);
        }

        if let Some(sub) = self.files.iter().find(|f| f.is_subtitle) {
            let sub_ext = file_extension(&sub.mrl);
            let sub_url = join_server_url(
                &ml.server_url,
                &format!("subtitle/{}.{sub_ext}", self.id),
            );
            let mut sub_res = XmlElement::with_text("res", sub_url);
            sub_res.set_attribute("protocolInfo", format!("http-get:*:text/{sub_ext}:*"));
            dest.add_child(sub_res);
        }

        Ok(())
    }
}

impl MlDumpable for MlPlaylist {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        _ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        dest.set_attribute("childCount", self.nb_present_media.to_string());
        dest.add_children([
            XmlElement::with_text("upnp:class", UPNP_CLASS_PLAYLIST),
            XmlElement::with_text("dc:title", &self.name),
        ]);
        Ok(())
    }
}

impl MlDumpable for MlAlbum {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        dest.set_attribute("childCount", self.nb_tracks.to_string());
        let thumb_url = album_thumbnail_url(&ml.server_url, self);
        dest.add_children([
            XmlElement::with_text("upnp:artist", &self.artist),
            XmlElement::with_text("upnp:class", UPNP_CLASS_ALBUM),
            XmlElement::with_text("dc:title", &self.title),
            XmlElement::with_text("dc:description", &self.summary),
            XmlElement::with_text("upnp:albumArtURI", thumb_url),
        ]);
        Ok(())
    }
}

impl MlDumpable for MlArtist {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        _ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        dest.set_attribute("childCount", self.nb_album.to_string());
        dest.add_children([
            XmlElement::with_text("upnp:class", UPNP_CLASS_ARTIST),
            XmlElement::with_text("dc:title", &self.name),
        ]);
        Ok(())
    }
}

impl MlDumpable for MlGenre {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        _ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        dest.set_attribute("childCount", self.nb_tracks.to_string());
        dest.add_children([
            XmlElement::with_text("upnp:class", UPNP_CLASS_GENRE),
            XmlElement::with_text("dc:title", &self.name),
        ]);
        Ok(())
    }
}

impl MlDumpable for MlFolder {
    fn ml_id(&self) -> i64 {
        self.id
    }

    fn dump_mlobject_metadata(
        &self,
        dest: &mut XmlElement,
        _ml: &MediaLibraryContext,
    ) -> VlcResult<()> {
        if self.banned {
            return Err(VlcError::InvalidArg(format!(
                "banned folder {} cannot be exposed in CDS",
                self.id
            )));
        }
        let path = vlc_uri2path(&self.mrl)?;
        dest.add_children([
            XmlElement::with_text("upnp:class", UPNP_CLASS_CONTAINER),
            XmlElement::with_text("dc:title", path),
        ]);
        Ok(())
    }
}

/// Dynamic CDS MediaLibrary container (`cds::MLContainer<MLHelper>`).
///
/// A versatile container that exposes MediaLibrary entities (media items,
/// albums, playlists, artists, genres, folders) through a [`MlHelper`]
/// implementation and delegates child XML element creation to `child`.
pub struct MLContainer<H, Child> {
    id: i64,
    parent_id: i64,
    name: Option<String>,
    ml: MediaLibraryContext,
    helper: H,
    child: Child,
}

impl<H, Child> fmt::Debug for MLContainer<H, Child> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MLContainer")
            .field("id", &self.id)
            .field("parent_id", &self.parent_id)
            .field("name", &self.name)
            .finish()
    }
}

impl<H, Child> MLContainer<H, Child>
where
    H: MlHelper,
    Child: CdsObject,
{
    /// Constructs a new `MLContainer` with an explicit helper instance.
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<impl Into<String>>,
        ml: MediaLibraryContext,
        helper: H,
        child: Child,
    ) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(Into::into),
            ml,
            helper,
            child,
        }
    }

    /// Returns a reference to the associated MediaLibrary context.
    pub fn ml_context(&self) -> &MediaLibraryContext {
        &self.ml
    }

    /// Returns a reference to the configured dynamic child object.
    pub fn child(&self) -> &Child {
        &self.child
    }

    /// Dumps metadata for a single retrieved MediaLibrary object into `dest`.
    fn dump_mlobject_metadata(&self, dest: &mut XmlElement, item: &H::Item) -> VlcResult<()> {
        item.dump_mlobject_metadata(dest, &self.ml)
    }
}

impl<H, Child> MLContainer<H, Child>
where
    H: MlHelper + Default,
    Child: CdsObject,
{
    /// Constructs a new `MLContainer` using `H::default()`.
    pub fn with_default_helper(
        id: i64,
        parent_id: i64,
        name: Option<impl Into<String>>,
        ml: MediaLibraryContext,
        child: Child,
    ) -> Self {
        Self::new(id, parent_id, name, ml, H::default(), child)
    }
}

impl<H, Child> CdsObject for MLContainer<H, Child>
where
    H: MlHelper,
    Child: CdsObject,
{
    fn id(&self) -> i64 {
        self.id
    }

    fn parent_id(&self) -> i64 {
        self.parent_id
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn object_type(&self) -> CdsObjectType {
        CdsObjectType::Container
    }

    fn dump_metadata(&self, dest: &mut XmlElement, extra: &ExtraId) -> VlcResult<()> {
        if let Some(extra_data) = extra {
            let ml_object = self.helper.get(&self.ml, extra_data.ml_id)?;
            self.dump_mlobject_metadata(dest, &ml_object)?;
        } else {
            let child_count = self.helper.count(&self.ml, None);
            dest.set_attribute("childCount", child_count.to_string());
            dest.add_child(XmlElement::with_text("upnp:class", UPNP_CLASS_CONTAINER));
        }
        Ok(())
    }
}

impl<H, Child> CdsContainer for MLContainer<H, Child>
where
    H: MlHelper,
    Child: CdsObject,
{
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> VlcResult<BrowseStats> {
        let query_params = params.to_query_params(!self.ml.share_private_media);
        let ml_id = extra.as_ref().map(|e| e.ml_id);
        let list = self.helper.list(&self.ml, &query_params, ml_id);

        let parent_dyn_id = self.get_dynamic_id(extra);
        for item in &list {
            let child_extra = Some(ExtraIdData {
                ml_id: item.ml_id(),
                parent: parent_dyn_id.clone(),
            });
            let mut elem = self.child.create_object_element(&child_extra);
            self.dump_mlobject_metadata(&mut elem, item)?;
            dest.add_child(elem);
        }

        let total_matches = self.helper.count(&self.ml, ml_id);
        Ok(BrowseStats {
            result_count: list.len(),
            total_matches,
        })
    }
}

/// Simple CDS item object (`cds::Item` child placeholder for container hierarchies).
#[derive(Debug, Clone)]
pub struct CdsItem {
    id: i64,
    parent_id: i64,
    name: Option<String>,
}

impl CdsItem {
    /// Creates a new dynamic CDS item descriptor.
    pub fn new(id: i64) -> Self {
        Self {
            id,
            parent_id: -1,
            name: None,
        }
    }
}

impl CdsObject for CdsItem {
    fn id(&self) -> i64 {
        self.id
    }

    fn parent_id(&self) -> i64 {
        self.parent_id
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn object_type(&self) -> CdsObjectType {
        CdsObjectType::Item
    }

    fn dump_metadata(&self, _dest: &mut XmlElement, _extra_id: &ExtraId) -> VlcResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct VecHelper<T> {
        items: Vec<T>,
    }

    impl<T: MlDumpable + Clone> MlHelper for VecHelper<T> {
        type Item = T;

        fn get(&self, _ml: &MediaLibraryContext, id: i64) -> VlcResult<Self::Item> {
            self.items
                .iter()
                .find(|item| item.ml_id() == id)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(format!("ml object {id}")))
        }

        fn count(&self, _ml: &MediaLibraryContext, _parent_ml_id: Option<i64>) -> usize {
            self.items.len()
        }

        fn list(
            &self,
            _ml: &MediaLibraryContext,
            params: &MlQueryParams,
            _parent_ml_id: Option<i64>,
        ) -> Vec<Self::Item> {
            let start = (params.offset as usize).min(self.items.len());
            let limit = if params.nb_results == 0 {
                self.items.len().saturating_sub(start)
            } else {
                params.nb_results as usize
            };
            self.items[start..].iter().take(limit).cloned().collect()
        }
    }

    #[test]
    fn root_container_dump_metadata_sets_child_count_and_class() {
        let helper = VecHelper {
            items: vec![
                MlAlbum {
                    id: 10,
                    title: "Kind of Blue".to_owned(),
                    summary: "Jazz classic".to_owned(),
                    artist: "Miles Davis".to_owned(),
                    nb_tracks: 5,
                    small_thumbnail: None,
                },
                MlAlbum {
                    id: 11,
                    title: "Blue Train".to_owned(),
                    summary: "Hard bop".to_owned(),
                    artist: "John Coltrane".to_owned(),
                    nb_tracks: 5,
                    small_thumbnail: None,
                },
            ],
        };
        let container = MLContainer::new(
            3,
            0,
            Some("Albums"),
            MediaLibraryContext::default(),
            helper,
            CdsItem::new(4),
        );

        let root_xml = container.browse_metadata(&None).unwrap();
        assert_eq!(root_xml.name, "container");
        assert_eq!(root_xml.attribute("id"), Some("3"));
        assert_eq!(root_xml.attribute("parentID"), Some("0"));
        assert_eq!(root_xml.attribute("childCount"), Some("2"));
        assert_eq!(root_xml.attribute("restricted"), Some("1"));
        assert_eq!(
            root_xml.child("upnp:class").and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_CONTAINER)
        );
        assert_eq!(
            root_xml.child("dc:title").and_then(|c| c.text.as_deref()),
            Some("Albums")
        );
    }

    #[test]
    fn dynamic_album_dump_metadata_and_browse_direct_children() {
        let ml = MediaLibraryContext {
            server_url: "http://192.168.1.10:8080/".to_owned(),
            share_private_media: false,
        };
        let album = MlAlbum {
            id: 42,
            title: "Time Out".to_owned(),
            summary: "Odd meters".to_owned(),
            artist: "Dave Brubeck".to_owned(),
            nb_tracks: 7,
            small_thumbnail: Some(MlThumbnail {
                status: MlThumbnailStatus::Available,
                mrl: "file:///tmp/cover.jpg".to_owned(),
            }),
        };
        let helper = VecHelper { items: vec![album] };
        let container = MLContainer::new(5, 3, Some("Album"), ml, helper, CdsItem::new(6));

        let extra = Some(ExtraIdData {
            ml_id: 42,
            parent: "3".to_owned(),
        });
        let album_xml = container.browse_metadata(&extra).unwrap();
        assert_eq!(album_xml.attribute("id"), Some("5:42(3)"));
        assert_eq!(album_xml.attribute("childCount"), Some("7"));
        assert_eq!(
            album_xml
                .child("upnp:class")
                .and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_ALBUM)
        );
        assert_eq!(
            album_xml
                .child("upnp:albumArtURI")
                .and_then(|c| c.text.as_deref()),
            Some("http://192.168.1.10:8080/thumbnail/small/album/42.jpg")
        );

        let mut didl = XmlElement::new("DIDL-Lite");
        let stats = container
            .browse_direct_children(
                &mut didl,
                BrowseParams {
                    offset: 0,
                    requested: 10,
                },
                &None,
            )
            .unwrap();
        assert_eq!(
            stats,
            BrowseStats {
                result_count: 1,
                total_matches: 1
            }
        );
        assert_eq!(didl.children.len(), 1);
        assert_eq!(didl.children[0].name, "item");
        assert_eq!(didl.children[0].attribute("id"), Some("6:42(5)"));
        assert_eq!(didl.children[0].attribute("parentID"), Some("5"));
    }

    #[test]
    fn playlist_artist_genre_and_folder_metadata_dump() {
        let ml = MediaLibraryContext::default();

        let playlist = MlPlaylist {
            id: 1,
            name: "Roadtrip".to_owned(),
            nb_present_media: 12,
        };
        let mut pl_el = XmlElement::new("container");
        playlist.dump_mlobject_metadata(&mut pl_el, &ml).unwrap();
        assert_eq!(pl_el.attribute("childCount"), Some("12"));
        assert_eq!(
            pl_el.child("upnp:class").and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_PLAYLIST)
        );

        let artist = MlArtist {
            id: 2,
            name: "Nina Simone".to_owned(),
            nb_album: 4,
        };
        let mut ar_el = XmlElement::new("container");
        artist.dump_mlobject_metadata(&mut ar_el, &ml).unwrap();
        assert_eq!(ar_el.attribute("childCount"), Some("4"));
        assert_eq!(
            ar_el.child("upnp:class").and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_ARTIST)
        );

        let genre = MlGenre {
            id: 3,
            name: "Soul".to_owned(),
            nb_tracks: 29,
        };
        let mut ge_el = XmlElement::new("container");
        genre.dump_mlobject_metadata(&mut ge_el, &ml).unwrap();
        assert_eq!(ge_el.attribute("childCount"), Some("29"));
        assert_eq!(
            ge_el.child("upnp:class").and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_GENRE)
        );

        let folder = MlFolder {
            id: 4,
            mrl: "file:///media/My%20Music/Jazz".to_owned(),
            banned: false,
        };
        let mut fo_el = XmlElement::new("container");
        folder.dump_mlobject_metadata(&mut fo_el, &ml).unwrap();
        assert_eq!(
            fo_el.child("dc:title").and_then(|c| c.text.as_deref()),
            Some("/media/My Music/Jazz")
        );
        assert_eq!(
            fo_el.child("upnp:class").and_then(|c| c.text.as_deref()),
            Some(UPNP_CLASS_CONTAINER)
        );
    }

    #[test]
    fn banned_folder_and_invalid_uri_return_error() {
        let ml = MediaLibraryContext::default();
        let banned = MlFolder {
            id: 9,
            mrl: "file:///secret".to_owned(),
            banned: true,
        };
        let mut el = XmlElement::new("container");
        assert!(matches!(
            banned.dump_mlobject_metadata(&mut el, &ml),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(
            vlc_uri2path("file:///C:/Users/Test%20User/Music").unwrap(),
            "C:/Users/Test User/Music"
        );
        assert!(vlc_uri2path("http://example.com/a").is_err());
    }
}
