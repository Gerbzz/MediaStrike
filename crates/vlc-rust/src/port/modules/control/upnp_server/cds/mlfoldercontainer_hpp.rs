//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/MLFolderContainer.hpp`.
//!
//! Original C++ header:
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// UPnP ContentDirectory class for generic folders/containers.
pub const UPNP_CLASS_CONTAINER: &str = "object.container";
/// UPnP ContentDirectory class for audio media items.
pub const UPNP_CLASS_AUDIO_ITEM: &str = "object.item.audioItem";
/// UPnP ContentDirectory class for video media items.
pub const UPNP_CLASS_VIDEO_ITEM: &str = "object.item.videoItem";

/// Lightweight XML DOM node matching `xml::Node` from `xml_wrapper.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// Lightweight XML DOM element matching `xml::Element` from `xml_wrapper.hpp`.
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
        elem.children.push(XmlNode::Text(text.into()));
        elem
    }

    /// Sets or updates an attribute on this element.
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| k == &name) {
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
    pub fn add_child(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Appends a child XML element.
    pub fn add_element(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Appends multiple child XML elements in order.
    pub fn add_elements(&mut self, children: impl IntoIterator<Item = XmlElement>) {
        for child in children {
            self.add_element(child);
        }
    }

    /// Iterates over direct child elements.
    pub fn child_elements(&self) -> impl Iterator<Item = &XmlElement> {
        self.children.iter().filter_map(|node| match node {
            XmlNode::Element(elem) => Some(elem),
            XmlNode::Text(_) => None,
        })
    }

    /// Finds the first direct child element matching `tag_name`.
    pub fn find_child(&self, tag_name: &str) -> Option<&XmlElement> {
        self.child_elements().find(|elem| elem.name == tag_name)
    }

    /// Concatenates direct text node children of this element.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for node in &self.children {
            if let XmlNode::Text(text) = node {
                out.push_str(text);
            }
        }
        out
    }
}

/// CDS object discriminator matching `cds::Object::Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectType {
    Item,
    Container,
}

/// Dynamic object identifier suffix matching `cds::Object::ExtraIdData`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional dynamic object extra identifier matching `cds::Object::ExtraId`.
pub type ExtraId = Option<ExtraIdData>;

/// Browse pagination parameters matching `cds::Container::BrowseParams`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BrowseParams {
    pub offset: u32,
    pub requested: u32,
}

impl BrowseParams {
    /// Converts browse pagination parameters to MediaLibrary query parameters.
    pub fn to_query_params(&self) -> MlQueryParams {
        MlQueryParams {
            nb_results: self.requested,
            offset: self.offset,
            public_only: false,
        }
    }
}

/// Browse result counts matching `cds::Container::BrowseStats`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BrowseStats {
    pub result_count: usize,
    pub total_matches: usize,
}

/// MediaLibrary query parameters matching `vlc_ml_query_params_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MlQueryParams {
    pub nb_results: u32,
    pub offset: u32,
    pub public_only: bool,
}

/// MediaLibrary folder descriptor matching `vlc_ml_folder_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlFolder {
    pub id: i64,
    pub name: Option<String>,
    pub mrl: String,
    pub nb_audio: u32,
    pub nb_video: u32,
    pub nb_media: u32,
    pub banned: bool,
}

/// MediaLibrary media type matching `vlc_ml_media_type_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// MediaLibrary media subtype matching `vlc_ml_media_subtype_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MlMediaSubtype {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// MediaLibrary album metadata matching `vlc_ml_album_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlAlbum {
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub summary: String,
}

/// MediaLibrary media descriptor matching `vlc_ml_media_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MlMedia {
    pub id: i64,
    pub media_type: MlMediaType,
    pub subtype: MlMediaSubtype,
    pub album_id: Option<i64>,
    pub title: String,
    pub mrl: String,
    pub year: u32,
    pub duration_ticks: VlcTick,
    pub is_public: bool,
    pub meta: VlcMeta,
}

impl MlMedia {
    /// Creates a media item with duration converted from milliseconds to `VlcTick`.
    pub fn new(
        id: i64,
        media_type: MlMediaType,
        title: impl Into<String>,
        mrl: impl Into<String>,
        duration_ms: i64,
        is_public: bool,
    ) -> Self {
        Self {
            id,
            media_type,
            subtype: MlMediaSubtype::Unknown,
            album_id: None,
            title: title.into(),
            mrl: mrl.into(),
            year: 0,
            duration_ticks: vlc_tick_from_ms(duration_ms),
            is_public,
            meta: VlcMeta::new(),
        }
    }
}

/// Backend abstraction over VLC's C medialibrary API (`vlc_ml_*`).
pub trait MediaLibraryBackend {
    fn get_folder(&self, id: i64) -> VlcResult<MlFolder>;
    fn get_album(&self, id: i64) -> VlcResult<MlAlbum>;
    fn list_subfolders(&self, params: &MlQueryParams, folder_id: i64) -> VlcResult<Vec<MlFolder>>;
    fn count_subfolders(&self, public_only: bool, folder_id: i64) -> usize;
    fn list_folder_media(&self, params: &MlQueryParams, folder_id: i64) -> VlcResult<Vec<MlMedia>>;
    fn count_folder_media(&self, public_only: bool, folder_id: i64) -> usize;
}

/// MediaLibrary access context matching `ml::MediaLibraryContext`.
#[derive(Debug)]
pub struct MediaLibraryContext<'a, B: MediaLibraryBackend + ?Sized> {
    pub handle: &'a B,
    pub share_private_media: bool,
}

impl<B: MediaLibraryBackend + ?Sized> Clone for MediaLibraryContext<'_, B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<B: MediaLibraryBackend + ?Sized> Copy for MediaLibraryContext<'_, B> {}

impl<'a, B: MediaLibraryBackend + ?Sized> MediaLibraryContext<'a, B> {
    pub fn new(handle: &'a B, share_private_media: bool) -> Self {
        Self {
            handle,
            share_private_media,
        }
    }

    /// Retrieves a folder and enforces `share_private_media` visibility rules
    /// matching `ml::Folder::get` and `ml::is_ml_object_private`.
    pub fn get_folder(&self, id: i64) -> VlcResult<MlFolder> {
        let folder = self.handle.get_folder(id)?;
        if !self.share_private_media && self.handle.count_folder_media(true, folder.id) == 0 {
            return Err(VlcError::Generic("Private element".to_owned()));
        }
        Ok(folder)
    }

    /// Retrieves an album by ID.
    pub fn get_album(&self, id: i64) -> VlcResult<MlAlbum> {
        self.handle.get_album(id)
    }

    /// Lists subfolders of `folder_id` with `public_only` applied from context.
    pub fn list_subfolders(
        &self,
        params: &MlQueryParams,
        folder_id: i64,
    ) -> VlcResult<Vec<MlFolder>> {
        let mut effective = *params;
        effective.public_only = !self.share_private_media;
        self.handle.list_subfolders(&effective, folder_id)
    }

    /// Counts subfolders of `folder_id` with `public_only` applied from context.
    pub fn count_subfolders(&self, folder_id: i64) -> usize {
        self.handle
            .count_subfolders(!self.share_private_media, folder_id)
    }

    /// Lists media items directly inside `folder_id` with `public_only` applied from context.
    pub fn list_folder_media(
        &self,
        params: &MlQueryParams,
        folder_id: i64,
    ) -> VlcResult<Vec<MlMedia>> {
        let mut effective = *params;
        effective.public_only = !self.share_private_media;
        self.handle.list_folder_media(&effective, folder_id)
    }

    /// Counts media items directly inside `folder_id` with `public_only` applied from context.
    pub fn count_folder_media(&self, folder_id: i64) -> usize {
        self.handle
            .count_folder_media(!self.share_private_media, folder_id)
    }
}

/// Shared object identity formatting helpers matching `cds::Object`.
fn get_dynamic_id_for(id: i64, extra_id: Option<&ExtraIdData>) -> String {
    match extra_id {
        None => id.to_string(),
        Some(extra) if extra.parent.is_empty() => format!("{id}:{}", extra.ml_id),
        Some(extra) => format!("{id}:{}({})", extra.ml_id, extra.parent),
    }
}

fn create_object_element_for(
    id: i64,
    parent_id: i64,
    name: Option<&str>,
    object_type: ObjectType,
    extra_id: Option<&ExtraIdData>,
) -> XmlElement {
    let tag = match object_type {
        ObjectType::Item => "item",
        ObjectType::Container => "container",
    };
    let mut elem = XmlElement::new(tag);

    if let Some(extra) = extra_id {
        elem.set_attribute("id", get_dynamic_id_for(id, Some(extra)));
        elem.set_attribute("parentID", &extra.parent);
    } else {
        elem.set_attribute("id", id.to_string());
        elem.set_attribute("parentID", parent_id.to_string());
    }

    if let Some(title) = name {
        elem.add_element(XmlElement::with_text("dc:title", title));
    }
    elem.set_attribute("restricted", "1");
    elem
}

/// Dynamic CDS media item matching `cds::Item`.
#[derive(Debug)]
pub struct CdsItem<'a, B: MediaLibraryBackend + ?Sized> {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub medialib: MediaLibraryContext<'a, B>,
}

impl<B: MediaLibraryBackend + ?Sized> Clone for CdsItem<'_, B> {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            parent_id: self.parent_id,
            name: self.name.clone(),
            medialib: self.medialib,
        }
    }
}

impl<'a, B: MediaLibraryBackend + ?Sized> CdsItem<'a, B> {
    /// Constructs a dynamic CDS item (`parent_id = -1`, `name = None`).
    pub fn new(id: i64, medialib: MediaLibraryContext<'a, B>) -> Self {
        Self {
            id,
            parent_id: -1,
            name: None,
            medialib,
        }
    }

    /// Creates the base `<item>` XML element for this CDS item.
    pub fn create_object_element(&self, extra_id: Option<&ExtraIdData>) -> XmlElement {
        create_object_element_for(
            self.id,
            self.parent_id,
            self.name.as_deref(),
            ObjectType::Item,
            extra_id,
        )
    }

    /// Dumps media metadata (`upnp:class`, `dc:title`, `dc:date`, optional album tags)
    /// into `dest`, matching `cds::Item::dump_mlobject_metadata`.
    pub fn dump_mlobject_metadata(
        dest: &mut XmlElement,
        media: &MlMedia,
        ml: &MediaLibraryContext<'_, B>,
    ) {
        let object_class = match media.media_type {
            MlMediaType::Audio => UPNP_CLASS_AUDIO_ITEM,
            MlMediaType::Video => UPNP_CLASS_VIDEO_ITEM,
            MlMediaType::Unknown => return,
        };

        let date = format!("{}-01-01", media.year);
        dest.add_elements([
            XmlElement::with_text("upnp:class", object_class),
            XmlElement::with_text("dc:title", &media.title),
            XmlElement::with_text("dc:date", date),
        ]);

        if media.subtype == MlMediaSubtype::AlbumTrack {
            if let Some(album_id) = media.album_id {
                if let Ok(album) = ml.get_album(album_id) {
                    dest.add_elements([
                        XmlElement::with_text("upnp:album", album.title),
                        XmlElement::with_text("upnp:artist", album.artist),
                    ]);
                }
            }
        }
    }
}

/// Converts a `file://` URI into a local filesystem path, mirroring `vlc_uri2path`.
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };

    let decoded = percent_decode(&path_part);
    if cfg!(windows) {
        // Windows file URIs take the form `file:///C:/dir` -> `C:\dir`.
        let trimmed = decoded.strip_prefix('/').unwrap_or(&decoded);
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Some(trimmed.replace('/', "\\"));
        }
        Some(decoded.replace('/', "\\"))
    } else {
        Some(decoded)
    }
}

fn percent_decode(input: &str) -> String {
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
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Extracts only the last folder component from a filesystem path, mirroring
/// `MLFolderContainer::dump_folder_metadata`.
pub fn extract_folder_name(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    let bytes = path.as_bytes();
    let mut end = bytes.len();
    while end > 1 && (bytes[end - 1] == b'/' || bytes[end - 1] == b'\\') {
        end -= 1;
    }
    let trimmed = &path[..end];
    match trimmed.rfind(['/', '\\']) {
        Some(idx) => trimmed[idx + 1..].to_owned(),
        None => trimmed.to_owned(),
    }
}

/// Common CDS object interface matching `cds::Object`.
pub trait CdsObject {
    fn id(&self) -> i64;
    fn parent_id(&self) -> i64;
    fn name(&self) -> Option<&str>;
    fn object_type(&self) -> ObjectType;
    fn create_object_element(&self, extra_id: Option<&ExtraIdData>) -> XmlElement;
    fn dump_metadata(&self, dest: &mut XmlElement, extra: &ExtraId) -> VlcResult<()>;

    fn browse_metadata(&self, extra_id: &ExtraId) -> VlcResult<XmlElement> {
        let mut elem = self.create_object_element(extra_id.as_ref());
        self.dump_metadata(&mut elem, extra_id)?;
        Ok(elem)
    }
}

/// CDS container interface matching `cds::Container`.
pub trait CdsContainer: CdsObject {
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> VlcResult<BrowseStats>;
}

/// MediaLibrary `IFolder` CDS container, ported from `cds::MLFolderContainer`.
#[derive(Debug)]
pub struct MLFolderContainer<'a, B: MediaLibraryBackend + ?Sized> {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub ml: MediaLibraryContext<'a, B>,
    pub child: CdsItem<'a, B>,
}

impl<'a, B: MediaLibraryBackend + ?Sized> MLFolderContainer<'a, B> {
    /// Constructs a new `MLFolderContainer`.
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<&str>,
        ml: MediaLibraryContext<'a, B>,
        child: CdsItem<'a, B>,
    ) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(str::to_owned),
            ml,
            child,
        }
    }

    /// Computes the dynamic UPnP CDS object ID for this container.
    pub fn get_dynamic_id(&self, extra_id: Option<&ExtraIdData>) -> String {
        get_dynamic_id_for(self.id, extra_id)
    }

    /// Creates the base `<container>` XML element for this folder container.
    pub fn create_object_element(&self, extra_id: Option<&ExtraIdData>) -> XmlElement {
        create_object_element_for(
            self.id,
            self.parent_id,
            self.name.as_deref(),
            ObjectType::Container,
            extra_id,
        )
    }

    /// Dumps folder title (last folder component of its MRL path) and UPnP class
    /// (`object.container`) into `dest`.
    pub fn dump_folder_metadata(dest: &mut XmlElement, folder: &MlFolder) {
        let title = match uri_to_path(&folder.mrl) {
            Some(path) => {
                let folder_name = extract_folder_name(&path);
                if folder_name.is_empty() {
                    path
                } else {
                    folder_name
                }
            }
            None => folder
                .name
                .clone()
                .unwrap_or_else(|| folder.mrl.clone()),
        };

        dest.add_elements([
            XmlElement::with_text("dc:title", title),
            XmlElement::with_text("upnp:class", UPNP_CLASS_CONTAINER),
        ]);
    }

    /// Dumps metadata for the folder container itself or a specific folder referenced by `extra`.
    pub fn dump_metadata(&self, dest: &mut XmlElement, extra: &ExtraId) -> VlcResult<()> {
        let Some(extra_data) = extra else {
            dest.set_attribute("childCount", "0");
            dest.add_element(XmlElement::with_text("upnp:class", UPNP_CLASS_CONTAINER));
            return Ok(());
        };

        let folder = self.ml.get_folder(extra_data.ml_id)?;
        Self::dump_folder_metadata(dest, &folder);
        Ok(())
    }

    /// Browses direct subfolders and direct media children of the folder identified by `extra`.
    pub fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> VlcResult<BrowseStats> {
        let extra_data = extra.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("MLFolderContainer requires an ExtraId".to_owned())
        })?;
        let query_params = params.to_query_params();

        let _folder = self.ml.get_folder(extra_data.ml_id)?;
        let parent_dyn_id = self.get_dynamic_id(extra.as_ref());

        let subfolders = self.ml.list_subfolders(&query_params, extra_data.ml_id)?;
        let subfolder_count = subfolders.len();
        for subfolder in &subfolders {
            let child_extra = ExtraIdData {
                ml_id: subfolder.id,
                parent: parent_dyn_id.clone(),
            };
            let mut elem = self.create_object_element(Some(&child_extra));
            Self::dump_folder_metadata(&mut elem, subfolder);
            dest.add_element(elem);
        }

        let media_items = self.ml.list_folder_media(&query_params, extra_data.ml_id)?;
        let media_count = media_items.len();
        for media in &media_items {
            let child_extra = ExtraIdData {
                ml_id: self.child.id,
                parent: parent_dyn_id.clone(),
            };
            let mut elem = self.child.create_object_element(Some(&child_extra));
            CdsItem::dump_mlobject_metadata(&mut elem, media, &self.ml);
            dest.add_element(elem);
        }

        Ok(BrowseStats {
            result_count: subfolder_count + media_count,
            total_matches: self.ml.count_subfolders(extra_data.ml_id)
                + self.ml.count_folder_media(extra_data.ml_id),
        })
    }
}

impl<B: MediaLibraryBackend + ?Sized> CdsObject for MLFolderContainer<'_, B> {
    fn id(&self) -> i64 {
        self.id
    }

    fn parent_id(&self) -> i64 {
        self.parent_id
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn object_type(&self) -> ObjectType {
        ObjectType::Container
    }

    fn create_object_element(&self, extra_id: Option<&ExtraIdData>) -> XmlElement {
        MLFolderContainer::create_object_element(self, extra_id)
    }

    fn dump_metadata(&self, dest: &mut XmlElement, extra: &ExtraId) -> VlcResult<()> {
        MLFolderContainer::dump_metadata(self, dest, extra)
    }
}

impl<B: MediaLibraryBackend + ?Sized> CdsContainer for MLFolderContainer<'_, B> {
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> VlcResult<BrowseStats> {
        MLFolderContainer::browse_direct_children(self, dest, params, extra)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct MockMediaLibrary {
        folders: HashMap<i64, MlFolder>,
        albums: HashMap<i64, MlAlbum>,
        subfolders: HashMap<i64, Vec<MlFolder>>,
        folder_media: HashMap<i64, Vec<MlMedia>>,
    }

    impl MockMediaLibrary {
        fn paginate<T: Clone>(items: &[T], params: &MlQueryParams) -> Vec<T> {
            let start = (params.offset as usize).min(items.len());
            let slice = &items[start..];
            if params.nb_results == 0 {
                slice.to_vec()
            } else {
                slice.iter().take(params.nb_results as usize).cloned().collect()
            }
        }
    }

    impl MediaLibraryBackend for MockMediaLibrary {
        fn get_folder(&self, id: i64) -> VlcResult<MlFolder> {
            self.folders
                .get(&id)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(format!("folder {id}")))
        }

        fn get_album(&self, id: i64) -> VlcResult<MlAlbum> {
            self.albums
                .get(&id)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(format!("album {id}")))
        }

        fn list_subfolders(
            &self,
            params: &MlQueryParams,
            folder_id: i64,
        ) -> VlcResult<Vec<MlFolder>> {
            let all = self.subfolders.get(&folder_id).map(Vec::as_slice).unwrap_or(&[]);
            let filtered: Vec<MlFolder> = all
                .iter()
                .filter(|f| !params.public_only || self.count_folder_media(true, f.id) > 0)
                .cloned()
                .collect();
            Ok(Self::paginate(&filtered, params))
        }

        fn count_subfolders(&self, public_only: bool, folder_id: i64) -> usize {
            self.subfolders
                .get(&folder_id)
                .map(|v| {
                    v.iter()
                        .filter(|f| !public_only || self.count_folder_media(true, f.id) > 0)
                        .count()
                })
                .unwrap_or(0)
        }

        fn list_folder_media(
            &self,
            params: &MlQueryParams,
            folder_id: i64,
        ) -> VlcResult<Vec<MlMedia>> {
            let all = self.folder_media.get(&folder_id).map(Vec::as_slice).unwrap_or(&[]);
            let filtered: Vec<MlMedia> = all
                .iter()
                .filter(|m| !params.public_only || m.is_public)
                .cloned()
                .collect();
            Ok(Self::paginate(&filtered, params))
        }

        fn count_folder_media(&self, public_only: bool, folder_id: i64) -> usize {
            self.folder_media
                .get(&folder_id)
                .map(|v| v.iter().filter(|m| !public_only || m.is_public).count())
                .unwrap_or(0)
        }
    }

    fn make_folder(id: i64, mrl: &str) -> MlFolder {
        MlFolder {
            id,
            name: None,
            mrl: mrl.to_owned(),
            nb_audio: 1,
            nb_video: 0,
            nb_media: 1,
            banned: false,
        }
    }

    #[test]
    fn extract_folder_name_and_uri_decode() {
        assert_eq!(extract_folder_name("/home/alice/My Music/"), "My Music");
        assert_eq!(extract_folder_name("/home/alice/My Music"), "My Music");
        assert_eq!(extract_folder_name(r"C:\Users\Alice\Videos\\"), "Videos");
        assert_eq!(extract_folder_name("/"), "");

        let path = uri_to_path("file:///home/alice/My%20Music/").expect("valid file URI");
        assert_eq!(extract_folder_name(&path), "My Music");
        assert_eq!(uri_to_path("http://example.com/media"), None);
    }

    #[test]
    fn dump_metadata_without_and_with_extra_id() {
        let mut backend = MockMediaLibrary::default();
        backend
            .folders
            .insert(10, make_folder(10, "file:///media/Soundtracks/"));
        backend.folder_media.insert(
            10,
            vec![MlMedia::new(
                100,
                MlMediaType::Audio,
                "Track 1",
                "file:///media/Soundtracks/track1.flac",
                180_000,
                true,
            )],
        );

        let ctx = MediaLibraryContext::new(&backend, false);
        let item = CdsItem::new(99, ctx);
        let container = MLFolderContainer::new(5, 0, Some("Folders"), ctx, item);

        let mut root_elem = container.create_object_element(None);
        container.dump_metadata(&mut root_elem, &None).unwrap();
        assert_eq!(root_elem.attribute("childCount"), Some("0"));
        assert_eq!(
            root_elem.find_child("upnp:class").map(XmlElement::text_content),
            Some(UPNP_CLASS_CONTAINER.to_owned())
        );

        let extra = Some(ExtraIdData {
            ml_id: 10,
            parent: "0".to_owned(),
        });
        let mut folder_elem = container.create_object_element(extra.as_ref());
        container.dump_metadata(&mut folder_elem, &extra).unwrap();
        assert_eq!(folder_elem.attribute("id"), Some("5:10(0)"));
        assert_eq!(
            folder_elem.find_child("dc:title").map(XmlElement::text_content),
            Some("Folders".to_owned())
        );
        let titles: Vec<String> = folder_elem
            .child_elements()
            .filter(|e| e.name == "dc:title")
            .map(XmlElement::text_content)
            .collect();
        assert_eq!(titles, vec!["Folders", "Soundtracks"]);
    }

    #[test]
    fn browse_direct_children_emits_subfolders_and_media() {
        let mut backend = MockMediaLibrary::default();
        backend.folders.insert(1, make_folder(1, "file:///srv/media/"));
        backend
            .folders
            .insert(2, make_folder(2, "file:///srv/media/Jazz/"));
        backend
            .subfolders
            .insert(1, vec![make_folder(2, "file:///srv/media/Jazz/")]);

        let mut song = MlMedia::new(
            42,
            MlMediaType::Audio,
            "Blue in Green",
            "file:///srv/media/blue.mp3",
            326_000,
            true,
        );
        song.year = 1959;
        let private_clip = MlMedia::new(
            43,
            MlMediaType::Video,
            "Private Clip",
            "file:///srv/media/private.mp4",
            10_000,
            false,
        );
        backend.folder_media.insert(1, vec![song, private_clip]);
        backend.folder_media.insert(
            2,
            vec![MlMedia::new(
                44,
                MlMediaType::Audio,
                "So What",
                "file:///srv/media/Jazz/sowhat.mp3",
                562_000,
                true,
            )],
        );

        let ctx = MediaLibraryContext::new(&backend, false);
        let item = CdsItem::new(9, ctx);
        let container = MLFolderContainer::new(4, 0, None, ctx, item);

        let extra = Some(ExtraIdData {
            ml_id: 1,
            parent: "0".to_owned(),
        });
        let mut didl = XmlElement::new("DIDL-Lite");
        let stats = container
            .browse_direct_children(&mut didl, BrowseParams { offset: 0, requested: 10 }, &extra)
            .unwrap();

        assert_eq!(stats.result_count, 2);
        assert_eq!(stats.total_matches, 2);

        let children: Vec<&XmlElement> = didl.child_elements().collect();
        assert_eq!(children.len(), 2);

        assert_eq!(children[0].name, "container");
        assert_eq!(children[0].attribute("id"), Some("4:2(4:1(0))"));
        assert_eq!(children[0].attribute("parentID"), Some("4:1(0)"));
        assert_eq!(
            children[0].find_child("dc:title").map(XmlElement::text_content),
            Some("Jazz".to_owned())
        );

        assert_eq!(children[1].name, "item");
        assert_eq!(children[1].attribute("id"), Some("9:9(4:1(0))"));
        assert_eq!(children[1].attribute("parentID"), Some("4:1(0)"));
        assert_eq!(
            children[1].find_child("upnp:class").map(XmlElement::text_content),
            Some(UPNP_CLASS_AUDIO_ITEM.to_owned())
        );
        assert_eq!(
            children[1].find_child("dc:title").map(XmlElement::text_content),
            Some("Blue in Green".to_owned())
        );
        assert_eq!(
            children[1].find_child("dc:date").map(XmlElement::text_content),
            Some("1959-01-01".to_owned())
        );
    }

    #[test]
    fn private_folder_is_blocked_unless_shared() {
        let mut backend = MockMediaLibrary::default();
        backend
            .folders
            .insert(7, make_folder(7, "file:///srv/private/"));
        backend.folder_media.insert(
            7,
            vec![MlMedia::new(
                70,
                MlMediaType::Video,
                "Secret",
                "file:///srv/private/secret.mkv",
                5_000,
                false,
            )],
        );

        let extra = Some(ExtraIdData {
            ml_id: 7,
            parent: "0".to_owned(),
        });

        let restricted_ctx = MediaLibraryContext::new(&backend, false);
        let restricted = MLFolderContainer::new(
            4,
            0,
            None,
            restricted_ctx,
            CdsItem::new(9, restricted_ctx),
        );
        let mut elem = XmlElement::new("container");
        assert!(restricted.dump_metadata(&mut elem, &extra).is_err());

        let shared_ctx = MediaLibraryContext::new(&backend, true);
        let shared =
            MLFolderContainer::new(4, 0, None, shared_ctx, CdsItem::new(9, shared_ctx));
        assert!(shared.dump_metadata(&mut elem, &extra).is_ok());
        assert_eq!(
            elem.find_child("dc:title").map(XmlElement::text_content),
            Some("private".to_owned())
        );
    }
}
