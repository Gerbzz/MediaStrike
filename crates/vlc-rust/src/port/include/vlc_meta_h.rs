//! Stream metadata definitions and manipulation APIs.
//!
//! Pure-Rust port of `videolan/vlc` upstream file `include/vlc_meta.h`
//! (with reference semantics from `src/input/meta.c`).
//!
//! Upstream provenance:
//! - Original copyright (C) 2004 VLC authors and VideoLAN (Laurent Aimar)
//! - Licensed under the GNU Lesser General Public License as published by the
//!   Free Software Foundation; either version 2.1 of the License, or (at your
//!   option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Number of standard metadata fields defined in [`VlcMetaType`].
pub const VLC_META_TYPE_COUNT: usize = 28;

/// Item metadata preparse status flag (`ITEM_PREPARSED`).
pub const ITEM_PREPARSED: i32 = 1;
/// Item artwork fetched status flag (`ITEM_ART_FETCHED`).
pub const ITEM_ART_FETCHED: i32 = 2;
/// Item artwork not found status flag (`ITEM_ART_NOTFOUND`).
pub const ITEM_ART_NOTFOUND: i32 = 4;

/// Well-known extra metadata key for MusicBrainz Album ID (`VLC_META_EXTRA_MB_ALBUMID`).
pub const VLC_META_EXTRA_MB_ALBUMID: &str = "MB_ALBUMID";

/// Standard stream metadata field identifiers (`vlc_meta_type_t`).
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
    URL = 10,
    Language = 11,
    NowPlaying = 12,
    ESNowPlaying = 13,
    Publisher = 14,
    EncodedBy = 15,
    ArtworkURL = 16,
    TrackID = 17,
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
    /// All [`VlcMetaType`] variants in canonical discriminant order.
    pub const ALL: [Self; VLC_META_TYPE_COUNT] = [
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
        Self::URL,
        Self::Language,
        Self::NowPlaying,
        Self::ESNowPlaying,
        Self::Publisher,
        Self::EncodedBy,
        Self::ArtworkURL,
        Self::TrackID,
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

    /// Converts a zero-based metadata index into a [`VlcMetaType`].
    pub const fn from_index(index: usize) -> Option<Self> {
        if index < VLC_META_TYPE_COUNT {
            Some(Self::ALL[index])
        } else {
            None
        }
    }

    /// Returns the zero-based table index for this metadata field.
    pub const fn as_index(self) -> usize {
        self as usize
    }

    /// Returns the canonical POSIX string label for this metadata type (`vlc_meta_TypeToString`).
    pub const fn as_str(self) -> &'static str {
        vlc_meta_type_to_string(self)
    }

    /// Returns the localized string label for this metadata type (`vlc_meta_TypeToLocalizedString`).
    pub fn as_localized_str(self) -> &'static str {
        vlc_meta_type_to_localized_string(self)
    }
}

impl fmt::Display for VlcMetaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Priority level of a metadata value (`vlc_meta_priority_t`).
///
/// Higher-priority metadata (e.g. inband stream metadata) takes precedence
/// over lower-priority metadata (e.g. basic or playlist metadata) during merges.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u8)]
pub enum VlcMetaPriority {
    #[default]
    Basic = 0,
    Playlist = 1,
    Inband = 2,
}

pub const VLC_META_PRIORITY_BASIC: VlcMetaPriority = VlcMetaPriority::Basic;
pub const VLC_META_PRIORITY_PLAYLIST: VlcMetaPriority = VlcMetaPriority::Playlist;
pub const VLC_META_PRIORITY_INBAND: VlcMetaPriority = VlcMetaPriority::Inband;

/// Returns the canonical POSIX string describing `meta_type` (`vlc_meta_TypeToString`).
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
        VlcMetaType::URL => "URL",
        VlcMetaType::Language => "Language",
        VlcMetaType::NowPlaying => "Now Playing",
        VlcMetaType::ESNowPlaying => "Now Playing",
        VlcMetaType::Publisher => "Publisher",
        VlcMetaType::EncodedBy => "Encoded by",
        VlcMetaType::ArtworkURL => "Artwork URL",
        VlcMetaType::TrackID => "Track ID",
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

/// Returns a localized string describing `meta_type` (`vlc_meta_TypeToLocalizedString`).
///
/// In pure-Rust builds without gettext catalogs, this returns the canonical
/// POSIX string from [`vlc_meta_type_to_string`].
pub fn vlc_meta_type_to_localized_string(meta_type: VlcMetaType) -> &'static str {
    vlc_meta_type_to_string(meta_type)
}

pub const VLC_META_TITLE: &str = vlc_meta_type_to_string(VlcMetaType::Title);
pub const VLC_META_ARTIST: &str = vlc_meta_type_to_string(VlcMetaType::Artist);
pub const VLC_META_GENRE: &str = vlc_meta_type_to_string(VlcMetaType::Genre);
pub const VLC_META_COPYRIGHT: &str = vlc_meta_type_to_string(VlcMetaType::Copyright);
pub const VLC_META_ALBUM: &str = vlc_meta_type_to_string(VlcMetaType::Album);
pub const VLC_META_TRACK_NUMBER: &str = vlc_meta_type_to_string(VlcMetaType::TrackNumber);
pub const VLC_META_DESCRIPTION: &str = vlc_meta_type_to_string(VlcMetaType::Description);
pub const VLC_META_RATING: &str = vlc_meta_type_to_string(VlcMetaType::Rating);
pub const VLC_META_DATE: &str = vlc_meta_type_to_string(VlcMetaType::Date);
pub const VLC_META_SETTING: &str = vlc_meta_type_to_string(VlcMetaType::Setting);
pub const VLC_META_URL: &str = vlc_meta_type_to_string(VlcMetaType::URL);
pub const VLC_META_LANGUAGE: &str = vlc_meta_type_to_string(VlcMetaType::Language);
pub const VLC_META_NOW_PLAYING: &str = vlc_meta_type_to_string(VlcMetaType::NowPlaying);
pub const VLC_META_PUBLISHER: &str = vlc_meta_type_to_string(VlcMetaType::Publisher);
pub const VLC_META_ENCODED_BY: &str = vlc_meta_type_to_string(VlcMetaType::EncodedBy);
pub const VLC_META_ART_URL: &str = vlc_meta_type_to_string(VlcMetaType::ArtworkURL);
pub const VLC_META_TRACKID: &str = vlc_meta_type_to_string(VlcMetaType::TrackID);
pub const VLC_META_DIRECTOR: &str = vlc_meta_type_to_string(VlcMetaType::Director);
pub const VLC_META_SEASON: &str = vlc_meta_type_to_string(VlcMetaType::Season);
pub const VLC_META_EPISODE: &str = vlc_meta_type_to_string(VlcMetaType::Episode);
pub const VLC_META_SHOW_NAME: &str = vlc_meta_type_to_string(VlcMetaType::ShowName);
pub const VLC_META_ACTORS: &str = vlc_meta_type_to_string(VlcMetaType::Actors);
pub const VLC_META_ALBUMARTIST: &str = vlc_meta_type_to_string(VlcMetaType::AlbumArtist);
pub const VLC_META_DISCNUMBER: &str = vlc_meta_type_to_string(VlcMetaType::DiscNumber);
pub const VLC_META_COMPILATION: &str = vlc_meta_type_to_string(VlcMetaType::Compilation);

/// A single prioritized metadata slot (`struct vlc_meta_value`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMetaValue {
    pub priority: VlcMetaPriority,
    pub value: Option<String>,
}

/// An extra (custom key-value) metadata entry with priority.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMetaExtraValue {
    pub priority: VlcMetaPriority,
    pub value: String,
}

/// Full stream metadata container (`struct vlc_meta_t`).
///
/// Stores fixed standard metadata fields indexed by [`VlcMetaType`], arbitrary
/// prioritized extra tags (`extra_tags`), and item preparse/art status flags.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMetaT {
    meta: [VlcMetaValue; VLC_META_TYPE_COUNT],
    extra_tags: HashMap<String, VlcMetaExtraValue>,
    status: i32,
}

impl Default for VlcMetaT {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMetaT {
    /// Allocates a new empty metadata container (`vlc_meta_New`).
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

    /// Sets a standard metadata field with an explicit priority (`vlc_meta_SetWithPriority`).
    ///
    /// Passing `None` clears the field value while updating its stored priority.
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

    /// Sets a standard metadata field with [`VlcMetaPriority::Basic`] (`vlc_meta_Set`).
    pub fn set(&mut self, meta_type: VlcMetaType, val: Option<&str>) {
        self.set_with_priority(meta_type, val, VlcMetaPriority::Basic);
    }

    /// Gets a standard metadata field and its stored priority (`vlc_meta_GetWithPriority`).
    pub fn get_with_priority(&self, meta_type: VlcMetaType) -> (Option<&str>, VlcMetaPriority) {
        let slot = &self.meta[meta_type.as_index()];
        (slot.value.as_deref(), slot.priority)
    }

    /// Gets a standard metadata field value (`vlc_meta_Get`).
    pub fn get(&self, meta_type: VlcMetaType) -> Option<&str> {
        self.meta[meta_type.as_index()].value.as_deref()
    }

    /// Sets or removes an extra metadata tag with priority (`vlc_meta_SetExtraWithPriority`).
    ///
    /// Passing `None` for `value` removes the key from `extra_tags`.
    pub fn set_extra_with_priority(
        &mut self,
        name: &str,
        value: Option<&str>,
        priority: VlcMetaPriority,
    ) {
        match value {
            Some(v) => {
                self.extra_tags.insert(
                    name.to_owned(),
                    VlcMetaExtraValue {
                        priority,
                        value: v.to_owned(),
                    },
                );
            }
            None => {
                self.extra_tags.remove(name);
            }
        }
    }

    /// Sets or removes an extra metadata tag with [`VlcMetaPriority::Basic`] (`vlc_meta_SetExtra`).
    pub fn set_extra(&mut self, name: &str, value: Option<&str>) {
        self.set_extra_with_priority(name, value, VlcMetaPriority::Basic);
    }

    /// Gets an extra metadata tag and its priority (`vlc_meta_GetExtraWithPriority`).
    pub fn get_extra_with_priority(&self, name: &str) -> Option<(&str, VlcMetaPriority)> {
        self.extra_tags
            .get(name)
            .map(|entry| (entry.value.as_str(), entry.priority))
    }

    /// Gets an extra metadata tag value (`vlc_meta_GetExtra`).
    pub fn get_extra(&self, name: &str) -> Option<&str> {
        self.extra_tags.get(name).map(|entry| entry.value.as_str())
    }

    /// Returns the number of extra metadata tags (`vlc_meta_GetExtraCount`).
    pub fn extra_count(&self) -> usize {
        self.extra_tags.len()
    }

    /// Returns a list of all extra metadata tag names (`vlc_meta_CopyExtraNames`).
    pub fn copy_extra_names(&self) -> Vec<String> {
        self.extra_tags.keys().cloned().collect()
    }

    /// Merges metadata from `src` into `self` respecting priority (`vlc_meta_Merge`).
    ///
    /// Standard fields and extra tags in `self` are overwritten only when `src`
    /// has a non-empty entry whose priority is greater than or equal to `self`'s
    /// priority. Status flags are combined with bitwise OR.
    pub fn merge(&mut self, src: &Self) {
        for i in 0..VLC_META_TYPE_COUNT {
            if let Some(ref src_val) = src.meta[i].value {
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

    /// Returns the item status bitmask (`vlc_meta_GetStatus`).
    pub fn status(&self) -> i32 {
        self.status
    }

    /// Sets the item status bitmask (`vlc_meta_SetStatus`).
    pub fn set_status(&mut self, status: i32) {
        self.status = status;
    }

    pub fn set_title(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Title, val);
    }

    pub fn set_artist(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Artist, val);
    }

    pub fn set_genre(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Genre, val);
    }

    pub fn set_copyright(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Copyright, val);
    }

    pub fn set_album(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Album, val);
    }

    pub fn set_track_num(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::TrackNumber, val);
    }

    pub fn set_description(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Description, val);
    }

    pub fn set_rating(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Rating, val);
    }

    pub fn set_date(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Date, val);
    }

    pub fn set_setting(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Setting, val);
    }

    pub fn set_url(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::URL, val);
    }

    pub fn set_language(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Language, val);
    }

    pub fn set_now_playing(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::NowPlaying, val);
    }

    pub fn set_es_now_playing(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::ESNowPlaying, val);
    }

    pub fn set_publisher(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Publisher, val);
    }

    pub fn set_encoded_by(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::EncodedBy, val);
    }

    pub fn set_art_url(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::ArtworkURL, val);
    }

    pub fn set_track_id(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::TrackID, val);
    }

    pub fn set_track_total(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::TrackTotal, val);
    }

    pub fn set_director(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Director, val);
    }

    pub fn set_season(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Season, val);
    }

    pub fn set_episode(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Episode, val);
    }

    pub fn set_show_name(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::ShowName, val);
    }

    pub fn set_actors(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Actors, val);
    }

    pub fn set_album_artist(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::AlbumArtist, val);
    }

    pub fn set_disc_number(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::DiscNumber, val);
    }

    pub fn set_disc_total(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::DiscTotal, val);
    }

    pub fn set_compilation(&mut self, val: Option<&str>) {
        self.set(VlcMetaType::Compilation, val);
    }

    /// Converts this structured container into the simplified prelude [`VlcMeta`] map.
    pub fn to_prelude_meta(&self) -> VlcMeta {
        let mut out = VlcMeta::new();
        for meta_type in VlcMetaType::ALL {
            if let Some(val) = self.get(meta_type) {
                out.set(meta_type.as_str(), val);
            }
        }
        for (key, entry) in &self.extra_tags {
            out.set(key.clone(), entry.value.clone());
        }
        out
    }
}

impl From<&VlcMetaT> for VlcMeta {
    fn from(src: &VlcMetaT) -> Self {
        src.to_prelude_meta()
    }
}

impl From<&VlcMeta> for VlcMetaT {
    fn from(src: &VlcMeta) -> Self {
        let mut meta = Self::new();
        for (key, val) in &src.fields {
            if let Some(meta_type) = VlcMetaType::ALL
                .into_iter()
                .find(|t| t.as_str() == key.as_str())
            {
                meta.set(meta_type, Some(val.as_str()));
            } else {
                meta.set_extra(key.as_str(), Some(val.as_str()));
            }
        }
        meta
    }
}

/// Allocates a new metadata container (`vlc_meta_New`).
pub fn vlc_meta_new() -> VlcMetaT {
    VlcMetaT::new()
}

/// Sets a metadata field with priority (`vlc_meta_SetWithPriority`).
pub fn vlc_meta_set_with_priority(
    meta: &mut VlcMetaT,
    meta_type: VlcMetaType,
    val: Option<&str>,
    priority: VlcMetaPriority,
) {
    meta.set_with_priority(meta_type, val, priority);
}

/// Gets a metadata field with priority (`vlc_meta_GetWithPriority`).
pub fn vlc_meta_get_with_priority(
    meta: &VlcMetaT,
    meta_type: VlcMetaType,
) -> (Option<&str>, VlcMetaPriority) {
    meta.get_with_priority(meta_type)
}

/// Sets or removes an extra metadata tag with priority (`vlc_meta_SetExtraWithPriority`).
pub fn vlc_meta_set_extra_with_priority(
    meta: &mut VlcMetaT,
    name: &str,
    value: Option<&str>,
    priority: VlcMetaPriority,
) {
    meta.set_extra_with_priority(name, value, priority);
}

/// Gets an extra metadata tag with priority (`vlc_meta_GetExtraWithPriority`).
pub fn vlc_meta_get_extra_with_priority<'a>(
    meta: &'a VlcMetaT,
    name: &str,
) -> Option<(&'a str, VlcMetaPriority)> {
    meta.get_extra_with_priority(name)
}

/// Returns the number of extra metadata tags (`vlc_meta_GetExtraCount`).
pub fn vlc_meta_get_extra_count(meta: &VlcMetaT) -> usize {
    meta.extra_count()
}

/// Returns all extra metadata tag names (`vlc_meta_CopyExtraNames`).
pub fn vlc_meta_copy_extra_names(meta: &VlcMetaT) -> Vec<String> {
    meta.copy_extra_names()
}

/// Merges `src` metadata into `dst` according to priority (`vlc_meta_Merge`).
pub fn vlc_meta_merge(dst: &mut VlcMetaT, src: &VlcMetaT) {
    dst.merge(src);
}

/// Returns the status bitmask of `meta` (`vlc_meta_GetStatus`).
pub fn vlc_meta_get_status(meta: &VlcMetaT) -> i32 {
    meta.status()
}

/// Sets the status bitmask of `meta` (`vlc_meta_SetStatus`).
pub fn vlc_meta_set_status(meta: &mut VlcMetaT, status: i32) {
    meta.set_status(status);
}

/// Metadata export context passed to a `"meta writer"` (`meta_export_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MetaExport {
    pub meta: VlcMetaT,
    pub file: Option<String>,
}

/// Trait implemented by metadata writer backends for [`input_item_write_meta`].
pub trait MetaWriter {
    fn write_meta(&self, export: &MetaExport) -> VlcResult<()>;
}

/// Writes item metadata to a local media file via a [`MetaWriter`] (`input_item_WriteMeta`).
pub fn input_item_write_meta(export: &MetaExport, writer: Option<&dyn MetaWriter>) -> VlcResult<()> {
    match export.file.as_deref() {
        Some(path) if !path.is_empty() => {}
        _ => {
            return Err(VlcError::InvalidArg(
                "meta export requires a local file path".to_owned(),
            ));
        }
    }
    match writer {
        Some(w) => w.write_meta(export),
        None => Err(VlcError::Unsupported(
            "no meta writer backend provided".to_owned(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_type_count_and_labels_match_upstream() {
        assert_eq!(VLC_META_TYPE_COUNT, 28);
        assert_eq!(VlcMetaType::ALL.len(), VLC_META_TYPE_COUNT);
        for (idx, meta_type) in VlcMetaType::ALL.into_iter().enumerate() {
            assert_eq!(meta_type.as_index(), idx);
            assert_eq!(VlcMetaType::from_index(idx), Some(meta_type));
            assert!(!meta_type.as_str().is_empty());
        }
        assert_eq!(VlcMetaType::from_index(VLC_META_TYPE_COUNT), None);
        assert_eq!(VLC_META_TITLE, "Title");
        assert_eq!(VLC_META_TRACK_NUMBER, "Track number");
        assert_eq!(VLC_META_EXTRA_MB_ALBUMID, "MB_ALBUMID");
    }

    #[test]
    fn set_get_and_remove_extra_with_priority() {
        let mut meta = vlc_meta_new();
        meta.set_title(Some("Example Song"));
        meta.set_with_priority(
            VlcMetaType::Artist,
            Some("Inband Artist"),
            VlcMetaPriority::Inband,
        );

        assert_eq!(meta.get(VlcMetaType::Title), Some("Example Song"));
        assert_eq!(
            meta.get_with_priority(VlcMetaType::Artist),
            (Some("Inband Artist"), VlcMetaPriority::Inband)
        );

        meta.set_extra_with_priority(
            VLC_META_EXTRA_MB_ALBUMID,
            Some("mb-123"),
            VlcMetaPriority::Playlist,
        );
        assert_eq!(meta.extra_count(), 1);
        assert_eq!(
            meta.get_extra_with_priority(VLC_META_EXTRA_MB_ALBUMID),
            Some(("mb-123", VlcMetaPriority::Playlist))
        );
        assert_eq!(
            meta.copy_extra_names(),
            vec![VLC_META_EXTRA_MB_ALBUMID.to_owned()]
        );

        // Passing None removes the extra tag.
        meta.set_extra(VLC_META_EXTRA_MB_ALBUMID, None);
        assert_eq!(meta.extra_count(), 0);
        assert_eq!(meta.get_extra(VLC_META_EXTRA_MB_ALBUMID), None);
    }

    #[test]
    fn merge_respects_priority_and_combines_status_flags() {
        let mut dst = VlcMetaT::new();
        dst.set_with_priority(
            VlcMetaType::Title,
            Some("Stream Title"),
            VlcMetaPriority::Inband,
        );
        dst.set_with_priority(
            VlcMetaType::Album,
            Some("Basic Album"),
            VlcMetaPriority::Basic,
        );
        dst.set_extra_with_priority("TAG_HIGH", Some("keep"), VlcMetaPriority::Inband);
        dst.set_extra_with_priority("TAG_EQ", Some("old"), VlcMetaPriority::Playlist);
        dst.set_status(ITEM_PREPARSED);

        let mut src = VlcMetaT::new();
        src.set_with_priority(
            VlcMetaType::Title,
            Some("Playlist Title"),
            VlcMetaPriority::Playlist,
        );
        src.set_with_priority(
            VlcMetaType::Album,
            Some("Playlist Album"),
            VlcMetaPriority::Playlist,
        );
        src.set_extra_with_priority("TAG_HIGH", Some("overwrite"), VlcMetaPriority::Playlist);
        src.set_extra_with_priority("TAG_EQ", Some("new"), VlcMetaPriority::Playlist);
        src.set_extra_with_priority("TAG_NEW", Some("added"), VlcMetaPriority::Basic);
        src.set_status(ITEM_ART_FETCHED);

        vlc_meta_merge(&mut dst, &src);

        // Lower-priority source must not overwrite Inband destination.
        assert_eq!(dst.get(VlcMetaType::Title), Some("Stream Title"));
        // Higher-or-equal priority source overwrites Basic destination.
        assert_eq!(
            dst.get_with_priority(VlcMetaType::Album),
            (Some("Playlist Album"), VlcMetaPriority::Playlist)
        );
        assert_eq!(dst.get_extra("TAG_HIGH"), Some("keep"));
        assert_eq!(dst.get_extra("TAG_EQ"), Some("new"));
        assert_eq!(dst.get_extra("TAG_NEW"), Some("added"));
        assert_eq!(dst.status(), ITEM_PREPARSED | ITEM_ART_FETCHED);
    }

    #[test]
    fn meta_export_and_prelude_roundtrip() {
        struct RecordingWriter;
        impl MetaWriter for RecordingWriter {
            fn write_meta(&self, export: &MetaExport) -> VlcResult<()> {
                if export.meta.get(VlcMetaType::Title).is_some() {
                    Ok(())
                } else {
                    Err(VlcError::Generic("missing title".to_owned()))
                }
            }
        }

        let mut meta = VlcMetaT::new();
        meta.set_title(Some("Track 1"));
        meta.set_extra("CUSTOM_KEY", Some("custom_val"));

        let prelude_meta = VlcMeta::from(&meta);
        assert_eq!(prelude_meta.get("Title"), Some("Track 1"));
        assert_eq!(prelude_meta.get("CUSTOM_KEY"), Some("custom_val"));

        let roundtrip = VlcMetaT::from(&prelude_meta);
        assert_eq!(roundtrip.get(VlcMetaType::Title), Some("Track 1"));
        assert_eq!(roundtrip.get_extra("CUSTOM_KEY"), Some("custom_val"));

        let missing_file = MetaExport {
            meta: meta.clone(),
            file: None,
        };
        assert!(matches!(
            input_item_write_meta(&missing_file, Some(&RecordingWriter)),
            Err(VlcError::InvalidArg(_))
        ));

        let valid_export = MetaExport {
            meta,
            file: Some("/media/song.flac".to_owned()),
        };
        assert_eq!(
            input_item_write_meta(&valid_export, Some(&RecordingWriter)),
            Ok(())
        );
        assert!(matches!(
            input_item_write_meta(&valid_export, None),
            Err(VlcError::Unsupported(_))
        ));
    }
}
