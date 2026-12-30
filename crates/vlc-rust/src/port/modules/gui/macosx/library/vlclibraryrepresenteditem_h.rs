//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryRepresentedItem.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), as published by the Free Software Foundation.
//!
//! `VLCLibraryRepresentedItem` wraps a media-library item together with its
//! parent container context (`parentType`, optional explicit `parentItem`, and
//! `positionInParent`) so macOS library views can lazily resolve the enclosing
//! media array, preserve duplicate playlist positions, and dispatch play,
//! queue, reveal-in-Finder, and move-to-trash actions.

use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::prelude::*;

/// Sentinel matching Foundation's `NSNotFound` for raw signed index interop.
pub const NS_NOT_FOUND: isize = -1;

/// Media type classification corresponding to `enum vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
    Stream = 3,
}

/// Parent group context corresponding to `VLCMediaLibraryParentGroupType`
/// from `VLCLibraryDataTypes.h`.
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

impl VlcMediaLibraryParentGroupType {
    /// Returns `true` when no parent group is specified, which defaults
    /// playback to individual item mode.
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }

    /// Returns `true` if this parent type uses library-model smart collections
    /// rather than an audio-group entity lookup.
    pub const fn is_smart_collection(self) -> bool {
        matches!(
            self,
            Self::AllFavorites
                | Self::FavoriteAudios
                | Self::MostPlayedAudios
                | Self::RecentlyAddedVideos
                | Self::RecentlyAddedAudios
                | Self::RecentAudios
        )
    }

    /// Returns `true` for the contiguous home video group range
    /// (`RecentVideos..=VideoLibrary`).
    pub const fn is_home_video_group(self) -> bool {
        matches!(self, Self::RecentVideos | Self::VideoLibrary)
    }
}

/// Trait corresponding to `VLCLocallyManipulableItemProtocol`.
pub trait VlcLocallyManipulableItem {
    /// Reveal the underlying file-backed item in the host file manager (Finder).
    fn reveal_in_finder(&self) -> VlcResult<()>;

    /// Move the underlying file-backed item to the system trash.
    fn move_to_trash(&self) -> VlcResult<()>;
}

/// Concrete media item record corresponding to `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub album_id: i64,
    pub artist_id: i64,
    pub genre_id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub mrl: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub is_file_backed: bool,
}

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            album_id: 0,
            artist_id: 0,
            genre_id: 0,
            media_type: VlcMlMediaType::Unknown,
            title: String::new(),
            mrl: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            is_file_backed: false,
        }
    }
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media item with the given library ID, media type, and title.
    pub fn new(library_id: i64, media_type: VlcMlMediaType, title: impl Into<String>) -> Self {
        Self {
            library_id,
            media_type,
            title: title.into(),
            ..Self::default()
        }
    }

    /// Builder helper to set the item's MRL and mark it file-backed when non-empty.
    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        let mrl = mrl.into();
        self.is_file_backed = mrl.starts_with("file://") || !mrl.is_empty();
        self.mrl = mrl;
        self
    }

    /// Builder helper to set audio grouping identifiers (`album_id`, `artist_id`, `genre_id`).
    pub const fn with_audio_ids(mut self, album_id: i64, artist_id: i64, genre_id: i64) -> Self {
        self.album_id = album_id;
        self.artist_id = artist_id;
        self.genre_id = genre_id;
        self
    }

    /// Builder helper to set duration from milliseconds.
    pub const fn with_duration_ms(mut self, duration_ms: i64) -> Self {
        self.duration = vlc_tick_from_ms(duration_ms);
        self
    }
}

impl VlcLocallyManipulableItem for VlcMediaLibraryMediaItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        if !self.is_file_backed || self.mrl.is_empty() {
            return Err(VlcError::Unsupported(format!(
                "media item {} ({}) is not file-backed",
                self.library_id, self.title
            )));
        }
        Ok(())
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        if !self.is_file_backed || self.mrl.is_empty() {
            return Err(VlcError::Unsupported(format!(
                "media item {} ({}) cannot be moved to trash without a backing file",
                self.library_id, self.title
            )));
        }
        Ok(())
    }
}

/// Trait corresponding to `VLCMediaLibraryItemProtocol`.
pub trait VlcMediaLibraryItem: VlcLocallyManipulableItem + Send + Sync {
    /// Unique library identifier for this item (`libraryID`).
    fn library_id(&self) -> i64;

    /// Human-readable display title (`displayString`).
    fn display_string(&self) -> &str;

    /// First representative media item (`firstMediaItem`).
    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem>;

    /// All media items represented by this item (`mediaItems`).
    fn media_items(&self) -> &[VlcMediaLibraryMediaItem];

    /// Optional matching parent group type when implementing audio group semantics.
    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        None
    }
}

impl VlcLocallyManipulableItem for [VlcMediaLibraryMediaItem] {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        match self.first() {
            Some(item) => item.reveal_in_finder(),
            None => Err(VlcError::NotFound("no media item to reveal".to_owned())),
        }
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        if self.is_empty() {
            return Err(VlcError::NotFound("no media items to move to trash".to_owned()));
        }
        for item in self {
            item.move_to_trash()?;
        }
        Ok(())
    }
}

/// Concrete single-media-item wrapper implementing `VlcMediaLibraryItem`.
#[derive(Debug, Clone)]
pub struct SingleMediaLibraryItem {
    pub media: VlcMediaLibraryMediaItem,
}

impl SingleMediaLibraryItem {
    pub fn new(media: VlcMediaLibraryMediaItem) -> Self {
        Self { media }
    }
}

impl VlcLocallyManipulableItem for SingleMediaLibraryItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        self.media.reveal_in_finder()
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        self.media.move_to_trash()
    }
}

impl VlcMediaLibraryItem for SingleMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.media.library_id
    }

    fn display_string(&self) -> &str {
        &self.media.title
    }

    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        Some(&self.media)
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        std::slice::from_ref(&self.media)
    }
}

/// Concrete container item (e.g. playlist, album, artist, genre) implementing `VlcMediaLibraryItem`.
#[derive(Debug, Clone)]
pub struct MediaLibraryContainerItem {
    pub library_id: i64,
    pub display_string: String,
    pub items: Vec<VlcMediaLibraryMediaItem>,
    pub matching_parent_type: Option<VlcMediaLibraryParentGroupType>,
}

impl MediaLibraryContainerItem {
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        items: Vec<VlcMediaLibraryMediaItem>,
    ) -> Self {
        Self {
            library_id,
            display_string: display_string.into(),
            items,
            matching_parent_type: None,
        }
    }

    pub const fn with_matching_parent_type(
        mut self,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        self.matching_parent_type = Some(parent_type);
        self
    }
}

impl VlcLocallyManipulableItem for MediaLibraryContainerItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        self.items.as_slice().reveal_in_finder()
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        self.items.as_slice().move_to_trash()
    }
}

impl VlcMediaLibraryItem for MediaLibraryContainerItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn first_media_item(&self) -> Option<&VlcMediaLibraryMediaItem> {
        self.items.first()
    }

    fn media_items(&self) -> &[VlcMediaLibraryMediaItem] {
        &self.items
    }

    fn matching_parent_type(&self) -> Option<VlcMediaLibraryParentGroupType> {
        self.matching_parent_type
    }
}

/// An append command produced by `VlcLibraryRepresentedItem::play` or `queue`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayQueueAppendOp {
    pub media_item: VlcMediaLibraryMediaItem,
    pub play_immediately: bool,
}

/// Destination sink receiving play-queue append commands.
pub trait VlcPlayQueueSink {
    fn append_item_to_play_queue(
        &mut self,
        media_item: &VlcMediaLibraryMediaItem,
        play_immediately: bool,
    ) -> VlcResult<()>;
}

/// Pure-Rust representation of `VLCLibraryRepresentedItem`.
///
/// Holds a media-library item along with optional parent context, lazily
/// resolving `parent_media_array` and `item_index_in_parent` on demand while
/// preserving explicit `position_in_parent` for playlists with duplicate items.
pub struct VlcLibraryRepresentedItem {
    item: Arc<dyn VlcMediaLibraryItem>,
    parent_type: VlcMediaLibraryParentGroupType,
    parent_item: Option<Arc<dyn VlcMediaLibraryItem>>,
    position_in_parent: Option<usize>,
    media_type: VlcMlMediaType,
    parent_media_array_cache: OnceLock<Vec<VlcMediaLibraryMediaItem>>,
    item_index_in_parent_cache: OnceLock<Option<usize>>,
}

impl fmt::Debug for VlcLibraryRepresentedItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryRepresentedItem")
            .field("item_library_id", &self.item.library_id())
            .field("item_display_string", &self.item.display_string())
            .field("parent_type", &self.parent_type)
            .field(
                "parent_item_library_id",
                &self.parent_item.as_ref().map(|p| p.library_id()),
            )
            .field("position_in_parent", &self.position_in_parent)
            .field("media_type", &self.media_type)
            .finish()
    }
}

impl VlcLibraryRepresentedItem {
    /// Converts a raw signed `NSInteger` position (`NS_NOT_FOUND` or `< 0`) into `Option<usize>`.
    pub const fn normalize_raw_position(raw: isize) -> Option<usize> {
        if raw < 0 {
            None
        } else {
            Some(raw as usize)
        }
    }

    /// Equivalent to `-[VLCLibraryRepresentedItem initWithItem:parentType:]`.
    ///
    /// Defaults `parent_item` to `None` and `position_in_parent` to `None` (`NSNotFound`).
    pub fn new(
        item: Arc<dyn VlcMediaLibraryItem>,
        parent_type: VlcMediaLibraryParentGroupType,
    ) -> Self {
        Self::with_parent(item, parent_type, None, None)
    }

    /// Equivalent to
    /// `-[VLCLibraryRepresentedItem initWithItem:parentType:parentItem:positionInParent:]`.
    pub fn with_parent(
        item: Arc<dyn VlcMediaLibraryItem>,
        parent_type: VlcMediaLibraryParentGroupType,
        parent_item: Option<Arc<dyn VlcMediaLibraryItem>>,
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
            parent_media_array_cache: OnceLock::new(),
            item_index_in_parent_cache: OnceLock::new(),
        }
    }

    /// Returns the wrapped media-library item (`@property (readonly) item`).
    pub fn item(&self) -> &Arc<dyn VlcMediaLibraryItem> {
        &self.item
    }

    /// Returns the parent group type (`@property (readonly) parentType`).
    pub const fn parent_type(&self) -> VlcMediaLibraryParentGroupType {
        self.parent_type
    }

    /// Returns the optional explicit parent item (`@property (readonly, nullable) parentItem`).
    pub fn parent_item(&self) -> Option<&Arc<dyn VlcMediaLibraryItem>> {
        self.parent_item.as_ref()
    }

    /// Returns the explicit position in parent (`@property (readonly) positionInParent`),
    /// required for playlists where `libraryID` lookup collapses duplicate items.
    pub const fn position_in_parent(&self) -> Option<usize> {
        self.position_in_parent
    }

    /// Returns the inferred media type of `item.firstMediaItem`.
    pub const fn media_type(&self) -> VlcMlMediaType {
        self.media_type
    }

    /// Lazily resolves and caches `parentMediaArray` from `parent_item` when present,
    /// or returns an empty slice when no parent context is set.
    pub fn parent_media_array(&self) -> &[VlcMediaLibraryMediaItem] {
        self.parent_media_array_with_loader(|_, _| Vec::new())
    }

    /// Lazily resolves and caches `parentMediaArray`, invoking `loader` when
    /// `parent_type != Unknown` and no explicit `parent_item` was provided.
    pub fn parent_media_array_with_loader<F>(&self, loader: F) -> &[VlcMediaLibraryMediaItem]
    where
        F: FnOnce(&dyn VlcMediaLibraryItem, VlcMediaLibraryParentGroupType) -> Vec<VlcMediaLibraryMediaItem>,
    {
        if self.parent_type.is_unknown() && self.parent_item.is_none() {
            return &[];
        }
        self.parent_media_array_cache
            .get_or_init(|| match &self.parent_item {
                Some(parent) => parent.media_items().to_vec(),
                None => loader(self.item.as_ref(), self.parent_type),
            })
            .as_slice()
    }

    /// Finds the index of `self.item` inside `items`, honoring `position_in_parent`
    /// when `parent_item` is set and the item at that position matches `library_id`.
    pub fn find_item_index_in_parent_media(
        &self,
        items: &[VlcMediaLibraryMediaItem],
    ) -> Option<usize> {
        let item_id = self.item.first_media_item()?.library_id;
        if self.parent_item.is_some() {
            if let Some(pos) = self.position_in_parent {
                if items.get(pos).is_some_and(|m| m.library_id == item_id) {
                    return Some(pos);
                }
            }
        }
        items.iter().position(|m| m.library_id == item_id)
    }

    /// Resolves `itemIndexInParent` (`@property (readonly) itemIndexInParent`),
    /// returning `position_in_parent` immediately if an explicit `parent_item` and
    /// `position_in_parent` were both supplied, otherwise searching `parent_media_array`.
    pub fn item_index_in_parent(&self) -> Option<usize> {
        if self.parent_item.is_some() && self.position_in_parent.is_some() {
            return self.position_in_parent;
        }
        *self.item_index_in_parent_cache.get_or_init(|| {
            let items = self.parent_media_array();
            self.find_item_index_in_parent_media(items)
        })
    }

    /// Resolves `itemIndexInParent` using a custom fallback list when `parent_item`
    /// is absent and `parent_type` is `Unknown`.
    pub fn item_index_in_parent_with_fallback<F>(&self, unknown_parent_items: F) -> Option<usize>
    where
        F: FnOnce(VlcMlMediaType) -> Vec<VlcMediaLibraryMediaItem>,
    {
        if self.parent_item.is_some() && self.position_in_parent.is_some() {
            return self.position_in_parent;
        }
        *self.item_index_in_parent_cache.get_or_init(|| {
            if let Some(parent) = &self.parent_item {
                self.find_item_index_in_parent_media(parent.media_items())
            } else if self.parent_type.is_unknown() {
                let items = unknown_parent_items(self.media_type);
                self.find_item_index_in_parent_media(&items)
            } else {
                let items = self.parent_media_array();
                self.find_item_index_in_parent_media(items)
            }
        })
    }

    /// Plans the ordered sequence of play-queue operations for `play` (`play_immediately = true`)
    /// or `queue` (`play_immediately = false`).
    pub fn plan_play_queue_ops(
        &self,
        play_immediately: bool,
        library_play_queue_mode: bool,
        playback_repeat_enabled: bool,
    ) -> Vec<PlayQueueAppendOp> {
        if library_play_queue_mode
            && (!self.parent_type.is_unknown() || self.parent_item.is_some())
        {
            self.plan_library_mode(play_immediately, playback_repeat_enabled)
        } else {
            self.plan_individual_mode(play_immediately)
        }
    }

    fn plan_individual_mode(&self, play_immediately: bool) -> Vec<PlayQueueAppendOp> {
        let mut next_play_immediately = play_immediately;
        self.item
            .media_items()
            .iter()
            .map(|media| {
                let op = PlayQueueAppendOp {
                    media_item: media.clone(),
                    play_immediately: next_play_immediately,
                };
                next_play_immediately = false;
                op
            })
            .collect()
    }

    fn plan_library_mode(
        &self,
        play_immediately: bool,
        playback_repeat_enabled: bool,
    ) -> Vec<PlayQueueAppendOp> {
        let has_explicit_container =
            self.parent_item.is_some() && !self.parent_type.is_unknown();
        let parent_items: &[VlcMediaLibraryMediaItem] = match &self.parent_item {
            Some(parent) if has_explicit_container => parent.media_items(),
            _ => self.parent_media_array(),
        };

        if parent_items.is_empty() {
            return if !has_explicit_container {
                self.plan_individual_mode(play_immediately)
            } else {
                Vec::new()
            };
        }

        let item_index = if has_explicit_container {
            self.find_item_index_in_parent_media(parent_items)
        } else {
            self.item_index_in_parent()
        };

        let starting_index = match item_index {
            Some(idx) => idx,
            None if !has_explicit_container => 0,
            None => return Vec::new(),
        };

        if starting_index >= parent_items.len() {
            return Vec::new();
        }

        let mut ops = Vec::with_capacity(parent_items.len());
        let mut next_play_immediately = play_immediately;

        for media in &parent_items[starting_index..] {
            ops.push(PlayQueueAppendOp {
                media_item: media.clone(),
                play_immediately: next_play_immediately,
            });
            next_play_immediately = false;
        }

        if playback_repeat_enabled {
            for media in &parent_items[..starting_index] {
                ops.push(PlayQueueAppendOp {
                    media_item: media.clone(),
                    play_immediately: false,
                });
            }
        }

        ops
    }

    /// Equivalent to `-[VLCLibraryRepresentedItem play]`.
    pub fn play(
        &self,
        sink: &mut dyn VlcPlayQueueSink,
        library_play_queue_mode: bool,
        playback_repeat_enabled: bool,
    ) -> VlcResult<usize> {
        let ops = self.plan_play_queue_ops(true, library_play_queue_mode, playback_repeat_enabled);
        for op in &ops {
            sink.append_item_to_play_queue(&op.media_item, op.play_immediately)?;
        }
        Ok(ops.len())
    }

    /// Equivalent to `-[VLCLibraryRepresentedItem queue]`.
    pub fn queue(
        &self,
        sink: &mut dyn VlcPlayQueueSink,
        library_play_queue_mode: bool,
        playback_repeat_enabled: bool,
    ) -> VlcResult<usize> {
        let ops = self.plan_play_queue_ops(false, library_play_queue_mode, playback_repeat_enabled);
        for op in &ops {
            sink.append_item_to_play_queue(&op.media_item, op.play_immediately)?;
        }
        Ok(ops.len())
    }
}

impl VlcLocallyManipulableItem for VlcLibraryRepresentedItem {
    fn reveal_in_finder(&self) -> VlcResult<()> {
        self.item.reveal_in_finder()
    }

    fn move_to_trash(&self) -> VlcResult<()> {
        self.item.move_to_trash()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingSink {
        ops: Vec<(i64, bool)>,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self { ops: Vec::new() }
        }
    }

    impl VlcPlayQueueSink for RecordingSink {
        fn append_item_to_play_queue(
            &mut self,
            media_item: &VlcMediaLibraryMediaItem,
            play_immediately: bool,
        ) -> VlcResult<()> {
            self.ops.push((media_item.library_id, play_immediately));
            Ok(())
        }
    }

    fn track(id: i64, title: &str, mrl: &str) -> VlcMediaLibraryMediaItem {
        VlcMediaLibraryMediaItem::new(id, VlcMlMediaType::Audio, title)
            .with_mrl(mrl)
            .with_audio_ids(10, 20, 30)
            .with_duration_ms(180_000)
    }

    #[test]
    fn defaults_and_position_preservation_for_duplicate_playlist_items() {
        let t1 = track(101, "Intro", "file:///music/intro.flac");
        let t2 = track(102, "Theme", "file:///music/theme.flac");
        let t2_dup = track(102, "Theme", "file:///music/theme.flac");

        let playlist: Arc<dyn VlcMediaLibraryItem> = Arc::new(MediaLibraryContainerItem::new(
            500,
            "My Playlist",
            vec![t1, t2, t2_dup.clone()],
        ));
        let item: Arc<dyn VlcMediaLibraryItem> = Arc::new(SingleMediaLibraryItem::new(t2_dup));

        let rep_default =
            VlcLibraryRepresentedItem::new(Arc::clone(&item), VlcMediaLibraryParentGroupType::Unknown);
        assert!(rep_default.parent_type().is_unknown());
        assert!(rep_default.parent_item().is_none());
        assert_eq!(rep_default.position_in_parent(), None);
        assert_eq!(VlcLibraryRepresentedItem::normalize_raw_position(NS_NOT_FOUND), None);
        assert_eq!(VlcLibraryRepresentedItem::normalize_raw_position(2), Some(2));

        let rep_playlist = VlcLibraryRepresentedItem::with_parent(
            item,
            VlcMediaLibraryParentGroupType::Playlist,
            Some(playlist),
            Some(2),
        );
        assert_eq!(rep_playlist.item_index_in_parent(), Some(2));
        assert_eq!(rep_playlist.parent_media_array().len(), 3);
    }

    #[test]
    fn play_and_queue_respect_library_mode_and_repeat_wraparound() {
        let t1 = track(1, "One", "file:///1.mp3");
        let t2 = track(2, "Two", "file:///2.mp3");
        let t3 = track(3, "Three", "file:///3.mp3");

        let album: Arc<dyn VlcMediaLibraryItem> = Arc::new(MediaLibraryContainerItem::new(
            77,
            "Album",
            vec![t1, t2.clone(), t3],
        ));
        let item: Arc<dyn VlcMediaLibraryItem> = Arc::new(SingleMediaLibraryItem::new(t2));
        let rep = VlcLibraryRepresentedItem::with_parent(
            item,
            VlcMediaLibraryParentGroupType::Album,
            Some(album),
            Some(1),
        );

        let mut sink = RecordingSink::new();
        let count = rep.play(&mut sink, true, true).expect("play succeeds");
        assert_eq!(count, 3);
        assert_eq!(sink.ops, vec![(2, true), (3, false), (1, false)]);

        let mut queue_sink = RecordingSink::new();
        let q_count = rep.queue(&mut queue_sink, false, true).expect("queue succeeds");
        assert_eq!(q_count, 1);
        assert_eq!(queue_sink.ops, vec![(2, false)]);
    }

    #[test]
    fn reveal_and_trash_propagate_file_backing_errors() {
        let unbacked = Arc::new(SingleMediaLibraryItem::new(VlcMediaLibraryMediaItem::new(
            9,
            VlcMlMediaType::Video,
            "Stream",
        )));
        let rep_unbacked =
            VlcLibraryRepresentedItem::new(unbacked, VlcMediaLibraryParentGroupType::Unknown);
        assert!(matches!(
            rep_unbacked.reveal_in_finder(),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            rep_unbacked.move_to_trash(),
            Err(VlcError::Unsupported(_))
        ));

        let backed = Arc::new(SingleMediaLibraryItem::new(track(
            10,
            "Clip",
            "file:///tmp/clip.mkv",
        )));
        let rep_backed =
            VlcLibraryRepresentedItem::new(backed, VlcMediaLibraryParentGroupType::Folder);
        assert_eq!(rep_backed.reveal_in_finder(), Ok(()));
        assert_eq!(rep_backed.move_to_trash(), Ok(()));
    }
}
