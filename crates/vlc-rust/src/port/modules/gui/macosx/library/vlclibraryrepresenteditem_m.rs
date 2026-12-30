//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryRepresentedItem.m`
//! (and its public interface from `VLCLibraryRepresentedItem.h`) from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryRepresentedItem.m`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream macOS GUI module is GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::sync::{Arc, Mutex};

/// Media type enum mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Stream = 3,
}

/// Playlist playback repeat mode mirroring `enum vlc_playlist_playback_repeat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPlaybackRepeat {
    #[default]
    None = 0,
    Current = 1,
    All = 2,
}

/// Parent group classification mirroring `VLCMediaLibraryParentGroupType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VlcMediaLibraryParentGroupType {
    #[default]
    Unknown = 0,
    Album = 1,
    Artist = 2,
    Show = 3,
    Genre = 4,
    Group = 5,
    Folder = 6,
    Playlist = 7,
    AudioLibrary = 8,
    RecentAudios = 9,
    RecentVideos = 10,
    VideoLibrary = 11,
    RecentlyAddedVideos = 12,
    RecentlyAddedAudios = 13,
    FavoriteAudios = 14,
    MostPlayedAudios = 15,
    AllFavorites = 16,
}

/// Local filesystem manipulation actions mirroring `VLCLocallyManipulableItemProtocol`.
pub trait VlcLocallyManipulableItemProtocol: Send + Sync {
    fn reveal_in_finder(&self);
    fn move_to_trash(&self);
}

/// Common protocol for media library items mirroring `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItemProtocol: VlcLocallyManipulableItemProtocol + fmt::Debug {
    fn library_id(&self) -> i64;
    fn display_string(&self) -> &str;
    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem>;
    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem>;

    fn iterate_media_items(&self, block: &mut dyn FnMut(&VlcMediaLibraryMediaItem)) {
        for item in self.media_items() {
            block(&item);
        }
    }

    /// Downcast helper equivalent to `[item isKindOfClass:VLCMediaLibraryMediaItem.class]`.
    fn as_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        None
    }

    /// Downcast helper equivalent to `[item isKindOfClass:VLCMediaLibraryAlbum.class]`.
    fn as_album(&self) -> Option<&VlcMediaLibraryAlbum> {
        None
    }

    /// Conformance helper equivalent to `[item conformsToProtocol:@protocol(VLCMediaLibraryAudioGroupProtocol)]`.
    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        None
    }
}

/// Concrete media item mirroring `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub artist_id: i64,
    pub album_id: i64,
    pub genre_id: i64,
    pub track_number: i32,
    pub disc_number: i32,
}

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            media_type: VlcMlMediaType::Unknown,
            title: String::new(),
            artist_id: 0,
            album_id: 0,
            genre_id: 0,
            track_number: 0,
            disc_number: 0,
        }
    }
}

impl VlcLocallyManipulableItemProtocol for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        Some(self.clone())
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        vec![self.clone()]
    }

    fn as_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        Some(self)
    }
}

/// Concrete album item mirroring `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryAlbum {
    pub library_id: i64,
    pub title: String,
    pub artist_id: i64,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLocallyManipulableItemProtocol for VlcMediaLibraryAlbum {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryAlbum {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.title
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.items.first().cloned()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }

    fn as_album(&self) -> Option<&VlcMediaLibraryAlbum> {
        Some(self)
    }

    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        Some(VlcMediaLibraryParentGroupType::Album)
    }
}

/// Concrete artist item mirroring `VLCMediaLibraryArtist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryArtist {
    pub library_id: i64,
    pub name: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLocallyManipulableItemProtocol for VlcMediaLibraryArtist {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryArtist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.items.first().cloned()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }

    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        Some(VlcMediaLibraryParentGroupType::Artist)
    }
}

/// Concrete genre item mirroring `VLCMediaLibraryGenre`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryGenre {
    pub library_id: i64,
    pub name: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLocallyManipulableItemProtocol for VlcMediaLibraryGenre {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryGenre {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.items.first().cloned()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }

    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        Some(VlcMediaLibraryParentGroupType::Genre)
    }
}

/// Concrete playlist item mirroring `VLCMediaLibraryPlaylist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMediaLibraryPlaylist {
    pub library_id: i64,
    pub name: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLocallyManipulableItemProtocol for VlcMediaLibraryPlaylist {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryPlaylist {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.name
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.items.first().cloned()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }
}

/// Synthetic container representing all audio groups mirroring `VLCLibraryAllAudioGroupsMediaLibraryItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryAllAudioGroupsMediaLibraryItem {
    pub display_string: String,
    pub according_to_parent_type: Option<VlcMediaLibraryParentGroupType>,
    pub items: Vec<VlcMediaLibraryMediaItem>,
}

impl VlcLibraryAllAudioGroupsMediaLibraryItem {
    pub fn new(
        display_string: impl Into<String>,
        according_to_parent_type: Option<VlcMediaLibraryParentGroupType>,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            display_string: display_string.into(),
            according_to_parent_type,
            items,
        }
    }
}

impl VlcLocallyManipulableItemProtocol for VlcLibraryAllAudioGroupsMediaLibraryItem {
    fn reveal_in_finder(&self) {}
    fn move_to_trash(&self) {}
}

impl VlcMediaLibraryItemProtocol for VlcLibraryAllAudioGroupsMediaLibraryItem {
    fn library_id(&self) -> i64 {
        0
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
        self.items.first().cloned()
    }

    fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
        self.items.clone()
    }
}

/// Host services needed by `VlcLibraryRepresentedItem` (mirroring `VLCMain`,
/// `VLCLibraryController`, `VLCLibraryModel`, and `VLCPlayQueueController`).
pub trait VlcLibraryContext {
    fn list_of_video_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn list_of_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem>;
    fn list_of_media_items_for_parent_type(
        &self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Vec<VlcMediaLibraryMediaItem>;
    fn album_with_id(&self, album_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>>;
    fn artist_with_id(&self, artist_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>>;
    fn genre_with_id(&self, genre_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>>;
    fn all_audio_groups_item(
        &self,
        display_string: &str,
        according_to_parent_type: Option<VlcMediaLibraryParentGroupType>,
    ) -> Arc<dyn VlcMediaLibraryItemProtocol> {
        Arc::new(VlcLibraryAllAudioGroupsMediaLibraryItem::new(
            display_string,
            according_to_parent_type,
            self.list_of_audio_media(),
        ))
    }

    fn library_play_queue_mode(&self) -> bool;
    fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat;
    fn append_item_to_play_queue(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
        play_immediately: bool,
    );
}

#[derive(Debug, Default)]
struct RepresentedItemCache {
    item_index_in_parent: Option<usize>,
    parent_media_array: Option<Vec<VlcMediaLibraryMediaItem>>,
}

/// Represents a media library item together with its parent context for play-queue insertion
/// and local file actions (`VLCLibraryRepresentedItem`).
pub struct VlcLibraryRepresentedItem {
    item: Arc<dyn VlcMediaLibraryItemProtocol>,
    parent_type: VlcMediaLibraryParentGroupType,
    parent_item: Option<Arc<dyn VlcMediaLibraryItemProtocol>>,
    position_in_parent: Option<usize>,
    media_type: VlcMlMediaType,
    cache: Mutex<RepresentedItemCache>,
}

impl fmt::Debug for VlcLibraryRepresentedItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryRepresentedItem")
            .field("item", &self.item)
            .field("parent_type", &self.parent_type)
            .field("parent_item", &self.parent_item)
            .field("position_in_parent", &self.position_in_parent)
            .field("media_type", &self.media_type)
            .finish()
    }
}

impl VlcLibraryRepresentedItem {
    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    pub fn new(
        item: Arc<dyn VlcMediaLibraryItemProtocol>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self::with_parent(item, parent_type, None, None)
    }

    /// Mirrors `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: Arc<dyn VlcMediaLibraryItemProtocol>,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<Arc<dyn VlcMediaLibraryItemProtocol>>,
        position_in_parent: Option<usize>,
    ) -> Self {
        let media_type = item
            .first_media_item()
            .map(|m| m.media_type)
            .unwrap_or(VlcMlMediaType::Unknown);
        Self {
            item,
            parent_type,
            parent_item,
            position_in_parent,
            media_type,
            cache: Mutex::new(RepresentedItemCache::default()),
        }
    }

    pub fn item(&self) -> &Arc<dyn VlcMediaLibraryItemProtocol> {
        &self.item
    }

    pub fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    pub fn parent_item(&self) -> Option<&Arc<dyn VlcMediaLibraryItemProtocol>> {
        self.parent_item.as_ref()
    }

    pub fn position_in_parent(&self) -> Option<usize> {
        self.position_in_parent
    }

    pub fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    /// Mirrors `-[VLCLibraryRepresentedItem itemIndexInParent]`.
    pub fn item_index_in_parent(&self, ctx: &dyn VlcLibraryContext) -> Option<usize> {
        if self.parent_item.is_some() {
            if let Some(pos) = self.position_in_parent {
                return Some(pos);
            }
        }

        let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if guard.item_index_in_parent.is_none() {
            drop(guard);
            let computed = self.find_item_index_in_parent(ctx);
            let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if guard.item_index_in_parent.is_none() {
                guard.item_index_in_parent = computed;
            }
            return guard.item_index_in_parent;
        }
        guard.item_index_in_parent
    }

    fn find_item_index_in_parent(&self, ctx: &dyn VlcLibraryContext) -> Option<usize> {
        let items = if let Some(parent_item) = &self.parent_item {
            parent_item.media_items()
        } else if self.parent_type == VlcMediaLibraryParentGroupType::Unknown {
            if self.media_type == VlcMlMediaType::Video {
                ctx.list_of_video_media()
            } else {
                ctx.list_of_audio_media()
            }
        } else {
            self.parent_media_array(ctx)
        };

        self.find_item_index_in_parent_media(&items)
    }

    /// Mirrors `-[VLCLibraryRepresentedItem findItemIndexInParentMedia:]`.
    pub fn find_item_index_in_parent_media(
        &self,
        items: &[VlcMediaLibraryMediaItem],
    ) -> Option<usize> {
        // Search by the first media item's library ID because library IDs for albums,
        // genres, and artists are namespace-specific and cannot match audio media lists.
        let item_id = self
            .item
            .first_media_item()
            .map(|m| m.library_id)
            .unwrap_or(0);

        if self.parent_item.is_some() {
            if let Some(pos) = self.position_in_parent {
                if pos < items.len() && items[pos].library_id == item_id {
                    return Some(pos);
                }
            }
        }

        items.iter().position(|media_item| media_item.library_id == item_id)
    }

    /// Mirrors `-[VLCLibraryRepresentedItem parentItemIdForAudioItem:]`.
    pub fn parent_item_id_for_audio_item(
        &self,
        item: &dyn VlcMediaLibraryItemProtocol,
    ) -> Option<i64> {
        if let Some(media_item) = item.as_media_item() {
            match self.parent_type {
                VlcMediaLibraryParentGroupType::Album => Some(media_item.album_id),
                VlcMediaLibraryParentGroupType::Artist => Some(media_item.artist_id),
                VlcMediaLibraryParentGroupType::Genre => Some(media_item.genre_id),
                _ => None,
            }
        } else if let Some(album) = item.as_album() {
            match self.parent_type {
                VlcMediaLibraryParentGroupType::Artist => Some(album.artist_id),
                VlcMediaLibraryParentGroupType::Genre => {
                    album.first_media_item().map(|m| m.genre_id)
                }
                _ => None,
            }
        } else {
            None
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem parentItemForAudioItem:]`.
    pub fn parent_item_for_audio_item(
        &self,
        item: &dyn VlcMediaLibraryItemProtocol,
        ctx: &dyn VlcLibraryContext,
    ) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>> {
        let parent_type = self.parent_type;
        if parent_type == VlcMediaLibraryParentGroupType::Unknown
            || parent_type == VlcMediaLibraryParentGroupType::AudioLibrary
        {
            return Some(ctx.all_audio_groups_item("All items", None));
        } else if let Some(matching) = self.item.matching_parent_type() {
            // If the parent item type and the actual item type match (e.g. playing an album
            // inside the albums view), queue across all items in that audio view.
            if matching == parent_type {
                return Some(ctx.all_audio_groups_item("All items", Some(self.parent_type)));
            }
        }

        let parent_item_id = self.parent_item_id_for_audio_item(item)?;
        match parent_type {
            VlcMediaLibraryParentGroupType::Album => ctx.album_with_id(parent_item_id),
            VlcMediaLibraryParentGroupType::Artist => ctx.artist_with_id(parent_item_id),
            VlcMediaLibraryParentGroupType::Genre => ctx.genre_with_id(parent_item_id),
            _ => None,
        }
    }

    fn parent_media_array_for_item(
        &self,
        item: &dyn VlcMediaLibraryItemProtocol,
        ctx: &dyn VlcLibraryContext,
    ) -> Vec<VlcMediaLibraryMediaItem> {
        if let Some(parent_item) = &self.parent_item {
            return parent_item.media_items();
        }

        if matches!(
            self.parent_type,
            VlcMediaLibraryParentGroupType::AllFavorites
                | VlcMediaLibraryParentGroupType::FavoriteAudios
                | VlcMediaLibraryParentGroupType::MostPlayedAudios
                | VlcMediaLibraryParentGroupType::RecentlyAddedVideos
                | VlcMediaLibraryParentGroupType::RecentlyAddedAudios
                | VlcMediaLibraryParentGroupType::RecentAudios
        ) {
            return ctx.list_of_media_items_for_parent_type(self.parent_type);
        }

        if self.media_type == VlcMlMediaType::Video {
            ctx.list_of_media_items_for_parent_type(self.parent_type)
        } else {
            self.parent_item_for_audio_item(item, ctx)
                .map(|parent| parent.media_items())
                .unwrap_or_default()
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem parentMediaArray]`.
    pub fn parent_media_array(&self, ctx: &dyn VlcLibraryContext) -> Vec<VlcMediaLibraryMediaItem> {
        let should_populate = {
            let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            let empty_or_none = guard
                .parent_media_array
                .as_ref()
                .map(|v| v.is_empty())
                .unwrap_or(true);
            (self.parent_type != VlcMediaLibraryParentGroupType::Unknown
                || self.parent_item.is_some())
                && empty_or_none
        };

        if should_populate {
            let computed = self.parent_media_array_for_item(self.item.as_ref(), ctx);
            let mut guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            let empty_or_none = guard
                .parent_media_array
                .as_ref()
                .map(|v| v.is_empty())
                .unwrap_or(true);
            if empty_or_none {
                guard.parent_media_array = Some(computed);
            }
            return guard.parent_media_array.clone().unwrap_or_default();
        }

        let guard = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.parent_media_array.clone().unwrap_or_default()
    }

    fn play_individual_mode_immediately(
        &self,
        play_immediately: bool,
        ctx: &mut dyn VlcLibraryContext,
    ) {
        let mut starting_play_immediately = play_immediately;
        self.item.iterate_media_items(&mut |media_item| {
            ctx.append_item_to_play_queue(media_item, starting_play_immediately);
            if starting_play_immediately {
                starting_play_immediately = false;
            }
        });
    }

    fn play_library_mode_immediately(
        &self,
        play_immediately: bool,
        ctx: &mut dyn VlcLibraryContext,
    ) {
        let mut starting_play_immediately = play_immediately;

        // Resolve a container row against the same current list that will be queued.
        let has_explicit_container = self.parent_item.is_some()
            && self.parent_type != VlcMediaLibraryParentGroupType::Unknown;
        let parent_items = if has_explicit_container {
            self.parent_item
                .as_ref()
                .map(|p| p.media_items())
                .unwrap_or_default()
        } else {
            self.parent_media_array(&*ctx)
        };
        let parent_item_count = parent_items.len();

        if parent_item_count == 0 {
            if !has_explicit_container {
                self.play_individual_mode_immediately(play_immediately, ctx);
            }
            return;
        }

        let item_index_in_parent = if has_explicit_container {
            self.find_item_index_in_parent_media(&parent_items)
        } else {
            self.item_index_in_parent(&*ctx)
        };

        let starting_index = match item_index_in_parent {
            None if !has_explicit_container => 0,
            None => return,
            Some(idx) => idx,
        };
        if starting_index >= parent_item_count {
            return;
        }

        for media_item in &parent_items[starting_index..parent_item_count] {
            ctx.append_item_to_play_queue(media_item, starting_play_immediately);
            if starting_play_immediately {
                starting_play_immediately = false;
            }
        }

        if ctx.playback_repeat() != VlcPlaylistPlaybackRepeat::None {
            for media_item in &parent_items[0..starting_index] {
                ctx.append_item_to_play_queue(media_item, false);
            }
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem playImmediately:]`.
    pub fn play_immediately(&self, play_immediately: bool, ctx: &mut dyn VlcLibraryContext) {
        if ctx.library_play_queue_mode()
            && (self.parent_type != VlcMediaLibraryParentGroupType::Unknown
                || self.parent_item.is_some())
        {
            self.play_library_mode_immediately(play_immediately, ctx);
        } else {
            self.play_individual_mode_immediately(play_immediately, ctx);
        }
    }

    /// Mirrors `-[VLCLibraryRepresentedItem play]`.
    pub fn play(&self, ctx: &mut dyn VlcLibraryContext) {
        self.play_immediately(true, ctx);
    }

    /// Mirrors `-[VLCLibraryRepresentedItem queue]`.
    pub fn queue(&self, ctx: &mut dyn VlcLibraryContext) {
        self.play_immediately(false, ctx);
    }
}

impl VlcLocallyManipulableItemProtocol for VlcLibraryRepresentedItem {
    fn reveal_in_finder(&self) {
        self.item.reveal_in_finder();
    }

    fn move_to_trash(&self) {
        self.item.move_to_trash();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct MockLibraryContext {
        audio_media: Vec<VlcMediaLibraryMediaItem>,
        video_media: Vec<VlcMediaLibraryMediaItem>,
        parent_type_lists: HashMap<VlcMediaLibraryParentGroupType, Vec<VlcMediaLibraryMediaItem>>,
        albums: HashMap<i64, Arc<dyn VlcMediaLibraryItemProtocol>>,
        artists: HashMap<i64, Arc<dyn VlcMediaLibraryItemProtocol>>,
        genres: HashMap<i64, Arc<dyn VlcMediaLibraryItemProtocol>>,
        library_play_queue_mode: bool,
        playback_repeat: VlcPlaylistPlaybackRepeat,
        queued: Vec<(i64, bool)>,
    }

    impl VlcLibraryContext for MockLibraryContext {
        fn list_of_video_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
            self.video_media.clone()
        }

        fn list_of_audio_media(&self) -> Vec<VlcMediaLibraryMediaItem> {
            self.audio_media.clone()
        }

        fn list_of_media_items_for_parent_type(
            &self,
            parent_type: VlcMediaLibraryParentGroupType,
        ) -> Vec<VlcMediaLibraryMediaItem> {
            self.parent_type_lists
                .get(&parent_type)
                .cloned()
                .unwrap_or_default()
        }

        fn album_with_id(&self, album_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>> {
            self.albums.get(&album_id).cloned()
        }

        fn artist_with_id(&self, artist_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>> {
            self.artists.get(&artist_id).cloned()
        }

        fn genre_with_id(&self, genre_id: i64) -> Option<Arc<dyn VlcMediaLibraryItemProtocol>> {
            self.genres.get(&genre_id).cloned()
        }

        fn library_play_queue_mode(&self) -> bool {
            self.library_play_queue_mode
        }

        fn playback_repeat(&self) -> VlcPlaylistPlaybackRepeat {
            self.playback_repeat
        }

        fn append_item_to_play_queue(
            &mut self,
            media_item: &VlcMediaLibraryMediaItem,
            play_immediately: bool,
        ) {
            self.queued.push((media_item.library_id, play_immediately));
        }
    }

    fn audio_track(id: i64, album_id: i64, artist_id: i64, genre_id: i64) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem {
            library_id: id,
            media_type: VlcMlMediaType::Audio,
            title: format!("Track {id}"),
            artist_id,
            album_id,
            genre_id,
            track_number: id as i32,
            disc_number: 1,
        }
    }

    #[test]
    fn test_item_index_in_parent_explicit_position_and_fallback() {
        let t1 = audio_track(10, 1, 2, 3);
        let t2 = audio_track(20, 1, 2, 3);
        let t1_dup = audio_track(10, 1, 2, 3);
        let playlist = Arc::new(VlcMediaLibraryPlaylist {
            library_id: 99,
            name: "Mix".into(),
            items: vec![t1.clone(), t2.clone(), t1_dup.clone()],
        });
        let ctx = MockLibraryContext::default();

        // Duplicate item at explicit position 2 should resolve to 2 rather than colliding at 0.
        let rep = VlcLibraryRepresentedItem::with_parent(
            Arc::new(t1_dup),
            VlcMediaLibraryParentGroupType::Playlist,
            Some(playlist.clone()),
            Some(2),
        );
        assert_eq!(rep.item_index_in_parent(&ctx), Some(2));
        assert_eq!(rep.find_item_index_in_parent_media(&playlist.media_items()), Some(2));

        // Stale/out-of-bounds position falls back to linear scan by library_id.
        let rep_stale = VlcLibraryRepresentedItem::with_parent(
            Arc::new(t2),
            VlcMediaLibraryParentGroupType::Playlist,
            Some(playlist.clone()),
            Some(99),
        );
        assert_eq!(rep_stale.find_item_index_in_parent_media(&playlist.media_items()), Some(1));
    }

    #[test]
    fn test_parent_item_id_and_audio_group_resolution() {
        let t1 = audio_track(1, 100, 200, 300);
        let t2 = audio_track(2, 100, 200, 300);
        let album = Arc::new(VlcMediaLibraryAlbum {
            library_id: 100,
            title: "Album 100".into(),
            artist_id: 200,
            items: vec![t1.clone(), t2.clone()],
        });

        let mut ctx = MockLibraryContext::default();
        ctx.audio_media = vec![t1.clone(), t2.clone()];
        ctx.albums.insert(100, album.clone());

        let rep_track_in_album = VlcLibraryRepresentedItem::new(
            Arc::new(t2.clone()),
            VlcMediaLibraryParentGroupType::Album,
        );
        assert_eq!(rep_track_in_album.parent_item_id_for_audio_item(&t2), Some(100));
        let resolved_parent = rep_track_in_album
            .parent_item_for_audio_item(&t2, &ctx)
            .expect("album should resolve");
        assert_eq!(resolved_parent.library_id(), 100);

        // Playing an album within the Albums view resolves to the all-audio-groups container.
        let rep_album_in_albums = VlcLibraryRepresentedItem::new(
            album.clone(),
            VlcMediaLibraryParentGroupType::Album,
        );
        assert_eq!(
            rep_album_in_albums.parent_item_id_for_audio_item(album.as_ref()),
            None
        );
        let all_groups = rep_album_in_albums
            .parent_item_for_audio_item(album.as_ref(), &ctx)
            .expect("matching audio group parent resolves to all-items container");
        assert_eq!(all_groups.display_string(), "All items");
        assert_eq!(all_groups.media_items().len(), 2);

        // Album under Genre reads genre_id from its first media item.
        let rep_album_in_genre = VlcLibraryRepresentedItem::new(
            album.clone(),
            VlcMediaLibraryParentGroupType::Genre,
        );
        assert_eq!(
            rep_album_in_genre.parent_item_id_for_audio_item(album.as_ref()),
            Some(300)
        );
    }

    #[test]
    fn test_play_library_mode_with_repeat_and_individual_fallback() {
        let t1 = audio_track(1, 10, 20, 30);
        let t2 = audio_track(2, 10, 20, 30);
        let t3 = audio_track(3, 10, 20, 30);
        let album = Arc::new(VlcMediaLibraryAlbum {
            library_id: 10,
            title: "Album".into(),
            artist_id: 20,
            items: vec![t1.clone(), t2.clone(), t3.clone()],
        });

        let mut ctx = MockLibraryContext::default();
        ctx.library_play_queue_mode = true;
        ctx.playback_repeat = VlcPlaylistPlaybackRepeat::All;
        ctx.albums.insert(10, album.clone());

        // Play starting from track 2 in Album with Repeat All: queues 2 (immediate), 3, then wraps to 1.
        let rep = VlcLibraryRepresentedItem::new(
            Arc::new(t2.clone()),
            VlcMediaLibraryParentGroupType::Album,
        );
        rep.play(&mut ctx);
        assert_eq!(ctx.queued, vec![(2, true), (3, false), (1, false)]);

        // Queue with Repeat None: only queues from starting_index onward, all with play_immediately=false.
        ctx.queued.clear();
        ctx.playback_repeat = VlcPlaylistPlaybackRepeat::None;
        rep.queue(&mut ctx);
        assert_eq!(ctx.queued, vec![(2, false), (3, false)]);

        // Empty implicit container falls back to individual mode.
        ctx.queued.clear();
        ctx.albums.clear();
        let rep_no_parent_items = VlcLibraryRepresentedItem::new(
            Arc::new(t1.clone()),
            VlcMediaLibraryParentGroupType::Album,
        );
        rep_no_parent_items.play(&mut ctx);
        assert_eq!(ctx.queued, vec![(1, true)]);

        // Empty explicit container does not fall back to individual mode.
        ctx.queued.clear();
        let empty_playlist = Arc::new(VlcMediaLibraryPlaylist {
            library_id: 50,
            name: "Empty".into(),
            items: Vec::new(),
        });
        let rep_empty_explicit = VlcLibraryRepresentedItem::with_parent(
            Arc::new(t1),
            VlcMediaLibraryParentGroupType::Playlist,
            Some(empty_playlist),
            None,
        );
        rep_empty_explicit.play(&mut ctx);
        assert!(ctx.queued.is_empty());
    }

    #[test]
    fn test_special_parent_types_video_and_local_manipulation() {
        #[derive(Debug)]
        struct SpyItem {
            media: VlcMediaLibraryMediaItem,
            revealed: AtomicUsize,
            trashed: AtomicUsize,
        }
        impl VlcLocallyManipulableItemProtocol for SpyItem {
            fn reveal_in_finder(&self) {
                self.revealed.fetch_add(1, Ordering::SeqCst);
            }
            fn move_to_trash(&self) {
                self.trashed.fetch_add(1, Ordering::SeqCst);
            }
        }
        impl VlcMediaLibraryItemProtocol for SpyItem {
            fn library_id(&self) -> i64 {
                self.media.library_id
            }
            fn display_string(&self) -> &str {
                &self.media.title
            }
            fn first_media_item(&self) -> Option<VlcMediaLibraryMediaItem> {
                Some(self.media.clone())
            }
            fn media_items(&self) -> Vec<VlcMediaLibraryMediaItem> {
                vec![self.media.clone()]
            }
            fn as_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
                Some(&self.media)
            }
        }

        let v1 = VlcMediaLibraryMediaItem {
            library_id: 77,
            media_type: VlcMlMediaType::Video,
            title: "Clip".into(),
            ..Default::default()
        };
        let spy = Arc::new(SpyItem {
            media: v1.clone(),
            revealed: AtomicUsize::new(0),
            trashed: AtomicUsize::new(0),
        });

        let mut ctx = MockLibraryContext::default();
        ctx.video_media = vec![v1.clone()];
        ctx.parent_type_lists.insert(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
            vec![v1.clone()],
        );

        let rep_unknown = VlcLibraryRepresentedItem::new(
            spy.clone(),
            VlcMediaLibraryParentGroupType::Unknown,
        );
        assert_eq!(rep_unknown.media_type(), VlcMlMediaType::Video);
        assert_eq!(rep_unknown.item_index_in_parent(&ctx), Some(0));

        let rep_recent = VlcLibraryRepresentedItem::new(
            spy.clone(),
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
        );
        assert_eq!(rep_recent.parent_media_array(&ctx), vec![v1]);

        rep_recent.reveal_in_finder();
        rep_recent.move_to_trash();
        assert_eq!(spy.revealed.load(Ordering::SeqCst), 1);
        assert_eq!(spy.trashed.load(Ordering::SeqCst), 1);
    }
}
