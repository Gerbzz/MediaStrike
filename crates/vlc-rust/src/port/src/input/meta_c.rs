//! Pure-Rust port of `videolan/vlc` `src/input/meta.c` (and `include/vlc_meta.h` metadata core).
//!
//! Copyright (C) 1998-2004 VLC authors and VideoLAN
//! Upstream authors: Antoine Cellerier <dionoea@videolan.org>, Clément Stenac <zorglub@videolan.org>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Total number of standard metadata slots (`VLC_META_TYPE_COUNT`).
pub const VLC_META_TYPE_COUNT: usize = 28;

/// Input item preparsed status flag (`ITEM_PREPARSED`).
pub const ITEM_PREPARSED: i32 = 1;
/// Input item art fetched status flag (`ITEM_ART_FETCHED`).
pub const ITEM_ART_FETCHED: i32 = 2;
/// Input item art not found status flag (`ITEM_ART_NOTFOUND`).
pub const ITEM_ART_NOTFOUND: i32 = 4;

/// Standard extra metadata key for MusicBrainz album ID (`VLC_META_EXTRA_MB_ALBUMID`).
pub const VLC_META_EXTRA_MB_ALBUMID: &str = "MB_ALBUMID";

/// Standard stream metadata fields (`vlc_meta_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(usize)]
pub enum VlcMetaType {
    Title = 0,
    Artist = 1,
    Genre = 2,
    Copyright = 3,
    Album = 4,
    TrackNumber = 5,
    Description = 6,
    Rating = 7,
    Date = 8,
    Setting = 9,
    Url = 10,
    Language = 11,
    NowPlaying = 12,
    EsNowPlaying = 13,
    Publisher = 14,
    EncodedBy = 15,
    ArtworkUrl = 16,
    TrackId = 17,
    TrackTotal = 18,
    Director = 19,
    Season = 20,
    Episode = 21,
    ShowName = 22,
    Actors = 23,
    AlbumArtist = 24,
    DiscNumber = 25,
    DiscTotal = 26,
    Compilation = 27,
}

impl VlcMetaType {
    /// All standard metadata types in canonical index order.
    pub const ALL: [VlcMetaType; VLC_META_TYPE_COUNT] = [
        Self::Title,
        Self::Artist,
        Self::Genre,
        Self::Copyright,
        Self::Album,
        Self::TrackNumber,
        Self::Description,
        Self::Rating,
        Self::Date,
        Self::Setting,
        Self::Url,
        Self::Language,
        Self::NowPlaying,
        Self::EsNowPlaying,
        Self::Publisher,
        Self::EncodedBy,
        Self::ArtworkUrl,
        Self::TrackId,
        Self::TrackTotal,
        Self::Director,
        Self::Season,
        Self::Episode,
        Self::ShowName,
        Self::Actors,
        Self::AlbumArtist,
        Self::DiscNumber,
        Self::DiscTotal,
        Self::Compilation,
    ];

    /// Converts a numeric index into a `VlcMetaType`, if in range `0..VLC_META_TYPE_COUNT`.
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < VLC_META_TYPE_COUNT {
            Some(Self::ALL[index])
        } else {
            None
        }
    }

    /// Returns the canonical table slot index for this metadata type.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the POSIX display string (`vlc_meta_TypeToString`).
    pub const fn as_str(self) -> &'static str {
        vlc_meta_type_to_string(self)
    }
}

impl fmt::Display for VlcMetaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Metadata priority level (`vlc_meta_priority_t`).
///
/// Higher priority values overwrite lower or equal priority values during merges.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u8)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
    Inband = 2,
}

/// Single metadata value entry (`struct vlc_meta_value`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMetaValue {
    pub priority: VlcMetaPriority,
    pub value: Option<String>,
}

/// Stream metadata container (`struct vlc_meta_t`).
///
/// Holds both the fixed table of `VLC_META_TYPE_COUNT` standard fields and an
/// arbitrary dictionary of extra metadata tags, each tagged with priority, plus
/// a status bitmask.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMetaData {
    meta: [VlcMetaValue; VLC_META_TYPE_COUNT],
    extra_tags: HashMap<String, VlcMetaValue>,
    status: i32,
}

impl Default for VlcMetaData {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMetaData {
    /// Constructs an empty metadata container (`vlc_meta_New`).
    pub fn new() -> Self {
        Self {
            meta: std::array::from_fn(|_| VlcMetaValue {
                priority: VlcMetaPriority::Basic,
                value: None,
            }),
            extra_tags: HashMap::new(),
            status: 0,
        }
    }

    /// Sets a standard metadata field with `VlcMetaPriority::Basic` (`vlc_meta_Set`).
    pub fn set(&mut self, meta_type: VlcMetaType, val: Option<&str>) {
        self.set_with_priority(meta_type, val, VlcMetaPriority::Basic);
    }

    /// Sets (or clears if `val` is `None`) a standard metadata field with priority
    /// (`vlc_meta_SetWithPriority`).
    pub fn set_with_priority(
        &mut self,
        meta_type: VlcMetaType,
        val: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        let slot = &mut self.meta[meta_type.as_index()];
        slot.value = val.map(str::to_owned);
        slot.priority = priority;
    }

    /// Gets a standard metadata field value (`vlc_meta_Get`).
    pub fn get(&self, meta_type: VlcMetaType) -> Option<&str> {
        self.meta[meta_type.as_index()].value.as_deref()
    }

    /// Gets a standard metadata field value and its priority (`vlc_meta_GetWithPriority`).
    pub fn get_with_priority(&self, meta_type: VlcMetaType) -> (Option<&str>, VlcMetaPriority) {
        let slot = &self.meta[meta_type.as_index()];
        (slot.value.as_deref(), slot.priority)
    }

    /// Sets an extra metadata tag with `VlcMetaPriority::Basic` (`vlc_meta_SetExtra`).
    pub fn set_extra(&mut self, name: &str, value: Option<&str>) {
        self.set_extra_with_priority(name, value, VlcMetaPriority::Basic);
    }

    /// Sets or removes an extra metadata tag with priority (`vlc_meta_SetExtraWithPriority`).
    ///
    /// Passing `value = None` removes any existing entry for `name`.
    pub fn set_extra_with_priority(
        &mut self,
        name: &str,
        value: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        self.extra_tags.remove(name);
        if let Some(v) = value {
            self.extra_tags.insert(
                name.to_owned(),
                VlcMetaValue {
                    priority,
                    value: Some(v.to_owned()),
                },
            );
        }
    }

    /// Gets an extra metadata tag value (`vlc_meta_GetExtra`).
    pub fn get_extra(&self, name: &str) -> Option<&str> {
        self.extra_tags
            .get(name)
            .and_then(|entry| entry.value.as_deref())
    }

    /// Gets an extra metadata tag value and priority (`vlc_meta_GetExtraWithPriority`).
    pub fn get_extra_with_priority(&self, name: &str) -> Option<(&str, VlcMetaPriority)> {
        let entry = self.extra_tags.get(name)?;
        let val = entry.value.as_deref()?;
        Some((val, entry.priority))
    }

    /// Returns the number of extra metadata tags (`vlc_meta_GetExtraCount`).
    pub fn extra_count(&self) -> usize {
        self.extra_tags.len()
    }

    /// Returns a freshly allocated list of all extra tag names (`vlc_meta_CopyExtraNames`).
    pub fn copy_extra_names(&self) -> Vec<String> {
        self.extra_tags.keys().cloned().collect()
    }

    /// Gets the status bitmask (`vlc_meta_GetStatus`).
    pub fn status(&self) -> i32 {
        self.status
    }

    /// Sets the status bitmask (`vlc_meta_SetStatus`).
    pub fn set_status(&mut self, status: i32) {
        self.status = status;
    }

    /// Merges `src` into `self` (`vlc_meta_Merge`).
    ///
    /// Standard and extra fields are overwritten only when `src` has a non-null
    /// value whose priority is greater than or equal to the existing priority in
    /// `self`. Status flags are bitwise-ORed.
    pub fn merge(&mut self, src: &VlcMetaData) {
        for i in 0..VLC_META_TYPE_COUNT {
            if let Some(src_val) = src.meta[i].value.as_ref() {
                if src.meta[i].priority >= self.meta[i].priority {
                    self.meta[i].value = Some(src_val.clone());
                    self.meta[i].priority = src.meta[i].priority;
                }
            }
        }

        for (key, src_entry) in &src.extra_tags {
            if let Some(dst_entry) = self.extra_tags.get(key) {
                if src_entry.priority < dst_entry.priority {
                    continue;
                }
            }
            self.extra_tags.insert(key.clone(), src_entry.clone());
        }

        self.status |= src.status;
    }

    /// Converts this structured metadata container into a flat `prelude::VlcMeta` map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut out = VlcMeta::new();
        for meta_type in VlcMetaType::ALL {
            if let Some(val) = self.get(meta_type) {
                out.set(meta_type.as_str(), val);
            }
        }
        for (key, entry) in &self.extra_tags {
            if let Some(val) = entry.value.as_deref() {
                out.set(key.clone(), val);
            }
        }
        out
    }
}

impl From<&VlcMetaData> for VlcMeta {
    fn from(meta: &VlcMetaData) -> Self {
        meta.to_vlc_meta()
    }
}

/// Returns the canonical POSIX name for a metadata type (`vlc_meta_TypeToString`).
pub const fn vlc_meta_type_to_string(meta_type: VlcMetaType) -> &'static str {
    match meta_type {
        VlcMetaType::Title => "Title",
        VlcMetaType::Artist => "Artist",
        VlcMetaType::Genre => "Genre",
        VlcMetaType::Copyright => "Copyright",
        VlcMetaType::Album => "Album",
        VlcMetaType::TrackNumber => "Track number",
        VlcMetaType::Description => "Description",
        VlcMetaType::Rating => "Rating",
        VlcMetaType::Date => "Date",
        VlcMetaType::Setting => "Setting",
        VlcMetaType::Url => "URL",
        VlcMetaType::Language => "Language",
        VlcMetaType::EsNowPlaying => "Now Playing",
        VlcMetaType::NowPlaying => "Now Playing",
        VlcMetaType::Publisher => "Publisher",
        VlcMetaType::EncodedBy => "Encoded by",
        VlcMetaType::ArtworkUrl => "Artwork URL",
        VlcMetaType::TrackId => "Track ID",
        VlcMetaType::TrackTotal => "Number of Tracks",
        VlcMetaType::Director => "Director",
        VlcMetaType::Season => "Season",
        VlcMetaType::Episode => "Episode",
        VlcMetaType::ShowName => "Show Name",
        VlcMetaType::Actors => "Actors",
        VlcMetaType::AlbumArtist => "Album Artist",
        VlcMetaType::DiscNumber => "Disc number",
        VlcMetaType::DiscTotal => "Total disc number",
        VlcMetaType::Compilation => "Compilation",
    }
}

/// Returns the localized name for a metadata type (`vlc_meta_TypeToLocalizedString`).
///
/// Without a runtime gettext catalog, this returns the POSIX name.
pub const fn vlc_meta_type_to_localized_string(meta_type: VlcMetaType) -> &'static str {
    vlc_meta_type_to_string(meta_type)
}

/// C-style constructor alias for `VlcMetaData::new` (`vlc_meta_New`).
pub fn vlc_meta_new() -> VlcMetaData {
    VlcMetaData::new()
}

/// C-style priority setter wrapper (`vlc_meta_SetWithPriority`).
pub fn vlc_meta_set_with_priority(
    meta: &mut VlcMetaData,
    meta_type: VlcMetaType,
    val: Option<&str>,
    priority: VlcMetaPriority,
) {
    meta.set_with_priority(meta_type, val, priority);
}

/// C-style priority getter wrapper (`vlc_meta_GetWithPriority`).
pub fn vlc_meta_get_with_priority<'a>(
    meta: &'a VlcMetaData,
    meta_type: VlcMetaType,
    priority: Option<&mut VlcMetaPriority>,
) -> Option<&'a str> {
    let (val, p) = meta.get_with_priority(meta_type);
    if let Some(out) = priority {
        *out = p;
    }
    val
}

/// C-style extra tag priority setter wrapper (`vlc_meta_SetExtraWithPriority`).
pub fn vlc_meta_set_extra_with_priority(
    meta: &mut VlcMetaData,
    name: &str,
    value: Option<&str>,
    priority: VlcMetaPriority,
) {
    meta.set_extra_with_priority(name, value, priority);
}

/// C-style extra tag priority getter wrapper (`vlc_meta_GetExtraWithPriority`).
pub fn vlc_meta_get_extra_with_priority<'a>(
    meta: &'a VlcMetaData,
    name: &str,
    priority: Option<&mut VlcMetaPriority>,
) -> Option<&'a str> {
    let (val, p) = meta.get_extra_with_priority(name)?;
    if let Some(out) = priority {
        *out = p;
    }
    Some(val)
}

/// C-style extra tag count wrapper (`vlc_meta_GetExtraCount`).
pub fn vlc_meta_get_extra_count(meta: &VlcMetaData) -> usize {
    meta.extra_count()
}

/// C-style extra tag name copy wrapper (`vlc_meta_CopyExtraNames`).
pub fn vlc_meta_copy_extra_names(meta: &VlcMetaData) -> Vec<String> {
    meta.copy_extra_names()
}

/// C-style status getter wrapper (`vlc_meta_GetStatus`).
pub fn vlc_meta_get_status(meta: &VlcMetaData) -> i32 {
    meta.status()
}

/// C-style status setter wrapper (`vlc_meta_SetStatus`).
pub fn vlc_meta_set_status(meta: &mut VlcMetaData, status: i32) {
    meta.set_status(status);
}

/// C-style merge wrapper (`vlc_meta_Merge`).
pub fn vlc_meta_merge(dst: &mut VlcMetaData, src: &VlcMetaData) {
    dst.merge(src);
}

/// Embedded attachment payload (`input_attachment_t` subset used for artwork extraction).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Maps an attachment MIME type to the artwork cache filename extension used in `meta.c`.
pub fn art_extension_for_mime(mime: &str) -> Option<&'static str> {
    match mime {
        "image/jpeg" => Some(".jpg"),
        "image/png" => Some(".png"),
        "image/x-pict" => Some(".pct"),
        _ => None,
    }
}

/// Host abstraction for `input_ExtractAttachmentAndCacheArt`.
pub trait ArtCacheContext {
    fn is_art_fetched(&self) -> bool;
    fn find_art_in_cache(&mut self) -> VlcResult<()>;
    fn get_attachment(&self, name: &str) -> Option<InputAttachment>;
    fn save_art(&mut self, data: &[u8], extension: Option<&str>) -> VlcResult<()>;
}

/// Extracts a named artwork attachment from an input stream and stores it in the art cache
/// (`input_ExtractAttachmentAndCacheArt`).
pub fn input_extract_attachment_and_cache_art<C: ArtCacheContext>(
    ctx: &mut C,
    name: &str,
) -> VlcResult<()> {
    if ctx.is_art_fetched() && ctx.find_art_in_cache().is_ok() {
        return Ok(());
    }

    let attachment = ctx
        .get_attachment(name)
        .ok_or_else(|| VlcError::NotFound(format!("art attachment {name} not found")))?;

    let ext = art_extension_for_mime(&attachment.mime);
    ctx.save_art(&attachment.data, ext)
}

/// Input item classification (`enum input_item_type_e` subset needed by `input_item_WriteMeta`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Metadata export request passed to `"meta writer"` modules (`meta_export_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MetaExport<'a> {
    pub uri: &'a str,
    pub file_path: String,
    pub meta: &'a VlcMetaData,
}

/// Input item view required by `input_item_WriteMeta`.
pub trait MetaWritableItem {
    fn item_type(&self) -> InputItemType;
    fn uri(&self) -> &str;
    fn meta(&self) -> &VlcMetaData;
}

/// Module hook corresponding to VLC's `"meta writer"` module capability.
pub trait MetaWriter {
    fn write_meta(&mut self, export: &MetaExport<'_>) -> VlcResult<()>;
}

/// Converts a local `file://` URI into a filesystem path (matching `vlc_uri2path` semantics
/// for local-file checks in `input_item_WriteMeta`), returning `None` for remote URIs.
pub fn file_uri_to_path(uri: &str) -> Option<String> {
    let rest = uri
        .get(..7)
        .filter(|prefix| prefix.eq_ignore_ascii_case("file://"))
        .map(|_| &uri[7..])?;

    let path_part = if let Some(after_slash) = rest.strip_prefix('/') {
        // Empty authority: `file:///...`
        after_slash
    } else if let Some(after_localhost) = rest
        .get(..10)
        .filter(|p| p.eq_ignore_ascii_case("localhost/"))
        .map(|_| &rest[10..])
    {
        after_localhost
    } else {
        // Non-local authority or malformed `file://` URI.
        return None;
    };

    // Strip any query or fragment component.
    let raw_path = path_part.split(['?', '#']).next().unwrap_or(path_part);
    let decoded = percent_decode_utf8(raw_path)?;

    // On Windows-style `/C:/...` paths, drop the leading slash; otherwise prepend `/`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/' {
        Some(decoded)
    } else {
        Some(format!("/{decoded}"))
    }
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let raw = input.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' {
            if i + 2 >= raw.len() {
                return None;
            }
            let hi = hex_val(raw[i + 1])?;
            let lo = hex_val(raw[i + 2])?;
            let byte = (hi << 4) | lo;
            if byte == 0 {
                return None;
            }
            out.push(byte);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Persists item metadata back to the underlying local media file (`input_item_WriteMeta`).
pub fn input_item_write_meta<I: MetaWritableItem, W: MetaWriter>(
    item: &I,
    writer: &mut W,
) -> VlcResult<()> {
    if item.item_type() != InputItemType::File {
        return Err(VlcError::Generic(
            "cannot write meta to non-file input item".to_owned(),
        ));
    }

    let uri = item.uri();
    let file_path = file_uri_to_path(uri)
        .ok_or_else(|| VlcError::Generic(format!("cannot write meta to remote media {uri}")))?;

    let export = MetaExport {
        uri,
        file_path,
        meta: item.meta(),
    };
    writer.write_meta(&export)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_to_string_covers_all_standard_slots() {
        assert_eq!(VlcMetaType::ALL.len(), VLC_META_TYPE_COUNT);
        assert_eq!(vlc_meta_type_to_string(VlcMetaType::Title), "Title");
        assert_eq!(
            vlc_meta_type_to_string(VlcMetaType::TrackNumber),
            "Track number"
        );
        assert_eq!(
            vlc_meta_type_to_string(VlcMetaType::TrackTotal),
            "Number of Tracks"
        );
        assert_eq!(
            vlc_meta_type_to_string(VlcMetaType::Compilation),
            "Compilation"
        );
        for (idx, meta_type) in VlcMetaType::ALL.iter().enumerate() {
            assert_eq!(meta_type.as_index(), idx);
            assert_eq!(VlcMetaType::from_index(idx), Some(*meta_type));
            assert!(!meta_type.as_str().is_empty());
        }
        assert_eq!(VlcMetaType::from_index(VLC_META_TYPE_COUNT), None);
    }

    #[test]
    fn set_get_and_merge_respects_priority_and_status() {
        let mut dst = vlc_meta_new();
        vlc_meta_set_with_priority(
            &mut dst,
            VlcMetaType::Title,
            Some("Playlist Title"),
            VlcMetaPriority::Playlist,
        );
        vlc_meta_set_with_priority(
            &mut dst,
            VlcMetaType::Artist,
            Some("Inband Artist"),
            VlcMetaPriority::Inband,
        );
        vlc_meta_set_extra_with_priority(&mut dst, "CUSTOM", Some("hi"), VlcMetaPriority::Playlist);
        vlc_meta_set_status(&mut dst, ITEM_PREPARSED);

        let mut src = vlc_meta_new();
        vlc_meta_set_with_priority(
            &mut src,
            VlcMetaType::Title,
            Some("Inband Title"),
            VlcMetaPriority::Inband,
        );
        vlc_meta_set_with_priority(
            &mut src,
            VlcMetaType::Artist,
            Some("Lower Artist"),
            VlcMetaPriority::Playlist,
        );
        vlc_meta_set_extra_with_priority(
            &mut src,
            "CUSTOM",
            Some("low"),
            VlcMetaPriority::Basic,
        );
        vlc_meta_set_extra_with_priority(
            &mut src,
            VLC_META_EXTRA_MB_ALBUMID,
            Some("mb-123"),
            VlcMetaPriority::Basic,
        );
        vlc_meta_set_status(&mut src, ITEM_ART_FETCHED);

        vlc_meta_merge(&mut dst, &src);

        let mut p = VlcMetaPriority::Basic;
        assert_eq!(
            vlc_meta_get_with_priority(&dst, VlcMetaType::Title, Some(&mut p)),
            Some("Inband Title")
        );
        assert_eq!(p, VlcMetaPriority::Inband);
        assert_eq!(dst.get(VlcMetaType::Artist), Some("Inband Artist"));
        assert_eq!(dst.get_extra("CUSTOM"), Some("hi"));
        assert_eq!(dst.get_extra(VLC_META_EXTRA_MB_ALBUMID), Some("mb-123"));
        assert_eq!(vlc_meta_get_extra_count(&dst), 2);
        assert_eq!(vlc_meta_get_status(&dst), ITEM_PREPARSED | ITEM_ART_FETCHED);

        // Removing an extra tag sets count back to 1.
        vlc_meta_set_extra_with_priority(&mut dst, "CUSTOM", None, VlcMetaPriority::Basic);
        assert_eq!(vlc_meta_get_extra_count(&dst), 1);
        assert_eq!(
            vlc_meta_copy_extra_names(&dst),
            vec![VLC_META_EXTRA_MB_ALBUMID.to_owned()]
        );
    }

    #[test]
    fn extract_attachment_maps_mime_and_respects_cache() {
        struct MockCache {
            fetched: bool,
            cached_ok: bool,
            saved: Vec<(Vec<u8>, Option<String>)>,
        }
        impl ArtCacheContext for MockCache {
            fn is_art_fetched(&self) -> bool {
                self.fetched
            }
            fn find_art_in_cache(&mut self) -> VlcResult<()> {
                if self.cached_ok {
                    Ok(())
                } else {
                    Err(VlcError::NotFound("cache miss".to_owned()))
                }
            }
            fn get_attachment(&self, name: &str) -> Option<InputAttachment> {
                (name == "cover.png").then(|| InputAttachment {
                    name: "cover.png".to_owned(),
                    mime: "image/png".to_owned(),
                    data: vec![1, 2, 3, 4],
                })
            }
            fn save_art(&mut self, data: &[u8], extension: Option<&str>) -> VlcResult<()> {
                self.saved.push((data.to_vec(), extension.map(str::to_owned)));
                Ok(())
            }
        }

        assert_eq!(art_extension_for_mime("image/jpeg"), Some(".jpg"));
        assert_eq!(art_extension_for_mime("image/png"), Some(".png"));
        assert_eq!(art_extension_for_mime("image/x-pict"), Some(".pct"));
        assert_eq!(art_extension_for_mime("image/webp"), None);

        let mut cache = MockCache {
            fetched: true,
            cached_ok: true,
            saved: Vec::new(),
        };
        input_extract_attachment_and_cache_art(&mut cache, "cover.png").unwrap();
        assert!(cache.saved.is_empty());

        cache.fetched = false;
        input_extract_attachment_and_cache_art(&mut cache, "cover.png").unwrap();
        assert_eq!(cache.saved, vec![(vec![1, 2, 3, 4], Some(".png".to_owned()))]);
    }

    #[test]
    fn write_meta_validates_file_type_and_local_uri() {
        struct Item {
            kind: InputItemType,
            uri: &'static str,
            meta: VlcMetaData,
        }
        impl MetaWritableItem for Item {
            fn item_type(&self) -> InputItemType {
                self.kind
            }
            fn uri(&self) -> &str {
                self.uri
            }
            fn meta(&self) -> &VlcMetaData {
                &self.meta
            }
        }
        struct MockWriter {
            exported_path: Option<String>,
        }
        impl MetaWriter for MockWriter {
            fn write_meta(&mut self, export: &MetaExport<'_>) -> VlcResult<()> {
                self.exported_path = Some(export.file_path.clone());
                Ok(())
            }
        }

        let meta = VlcMetaData::new();
        let mut writer = MockWriter { exported_path: None };

        let stream = Item {
            kind: InputItemType::Stream,
            uri: "file:///tmp/a.mp3",
            meta: meta.clone(),
        };
        assert!(input_item_write_meta(&stream, &mut writer).is_err());

        let remote = Item {
            kind: InputItemType::File,
            uri: "https://example.com/song.mp3",
            meta: meta.clone(),
        };
        assert!(input_item_write_meta(&remote, &mut writer).is_err());

        let local = Item {
            kind: InputItemType::File,
            uri: "file:///tmp/my%20song.mp3",
            meta,
        };
        input_item_write_meta(&local, &mut writer).unwrap();
        assert_eq!(writer.exported_path.as_deref(), Some("/tmp/my song.mp3"));
        assert_eq!(
            file_uri_to_path("file:///C:/Music/track.flac").as_deref(),
            Some("C:/Music/track.flac")
        );
    }
}
