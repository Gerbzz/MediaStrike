//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSArray+VLCAdditions.m`
//! (with declarations from `modules/gui/macosx/extensions/NSArray+VLCAdditions.h`).
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! as distributed with upstream VideoLAN VLC.

use crate::prelude::*;

/// Sentinel index matching Apple Foundation's `NSNotFound` for `NSInteger` return paths.
pub const NS_NOT_FOUND: isize = isize::MAX;

/// Media type classification mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown = 0,
    Video = 1,
    Audio = 2,
}

/// Media subtype classification mirroring `vlc_ml_media_subtype_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaSubtype {
    #[default]
    Unknown = 0,
    ShowEpisode = 1,
    Movie = 2,
    AlbumTrack = 3,
}

/// Minimal representation of upstream `vlc_ml_media_t` required by `NSArray+VLCAdditions`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMlMedia {
    pub id: i64,
    pub media_type: VlcMlMediaType,
    pub subtype: VlcMlMediaSubtype,
    pub year: i32,
    /// Duration in milliseconds (`vlc_ml_media_t::i_duration`).
    pub duration_ms: i64,
    pub play_count: u32,
    pub progress: f64,
    pub title: String,
    pub filename: String,
    pub small_artwork_mrl: Option<String>,
    pub is_favorite: bool,
    pub is_public: bool,
}

impl Default for VlcMlMedia {
    fn default() -> Self {
        Self {
            id: 0,
            media_type: VlcMlMediaType::Unknown,
            subtype: VlcMlMediaSubtype::Unknown,
            year: 0,
            duration_ms: 0,
            play_count: 0,
            progress: 0.0,
            title: String::new(),
            filename: String::new(),
            small_artwork_mrl: None,
            is_favorite: false,
            is_public: false,
        }
    }
}

/// Representation of upstream `vlc_ml_media_list_t`.
///
/// Entries are modeled as `Option<VlcMlMedia>` so callers can also represent
/// per-element initialization failure (analogous to `[[VLCMediaLibraryMediaItem alloc] initWithMediaItem:]`
/// returning `nil` and being skipped).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcMlMediaList {
    pub items: Vec<Option<VlcMlMedia>>,
}

impl VlcMlMediaList {
    /// Creates a media list from concrete `VlcMlMedia` entries.
    pub fn from_media<I>(items: I) -> Self
    where
        I: IntoIterator<Item = VlcMlMedia>,
    {
        Self {
            items: items.into_iter().map(Some).collect(),
        }
    }

    /// Creates a media list from optional `VlcMlMedia` entries.
    pub fn from_optional_media<I>(items: I) -> Self
    where
        I: IntoIterator<Item = Option<VlcMlMedia>>,
    {
        Self {
            items: items.into_iter().collect(),
        }
    }

    /// Number of items in the list (`i_nb_items`).
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the list has no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Trait mirroring `VLCMediaLibraryItemProtocol` (`libraryID`).
pub trait VlcMediaLibraryItem {
    /// Unique media library database identifier (`libraryID`).
    fn library_id(&self) -> i64;
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub media_subtype: VlcMlMediaSubtype,
    pub year: i32,
    /// Duration in milliseconds as stored on `VLCMediaLibraryMediaItem.duration`.
    pub duration_ms: i64,
    /// Duration converted into VLC ticks (`VlcTick`).
    pub duration_ticks: VlcTick,
    pub play_count: u32,
    pub progress: f64,
    pub title: String,
    pub filename: String,
    pub small_artwork_generated: bool,
    pub small_artwork_mrl: Option<String>,
    pub primary_actionable_detail: bool,
    pub secondary_actionable_detail: bool,
    pub favorited: bool,
}

impl VlcMediaLibraryMediaItem {
    /// Initializes a `VlcMediaLibraryMediaItem` from an optional `VlcMlMedia`,
    /// mirroring `-[VLCMediaLibraryMediaItem initWithMediaItem:]`.
    pub fn init_with_media_item(media: Option<&VlcMlMedia>) -> Option<Self> {
        let media = media?;
        let is_album_track = media.subtype == VlcMlMediaSubtype::AlbumTrack;
        let small_artwork_generated = media.small_artwork_mrl.is_some();

        Some(Self {
            library_id: media.id,
            media_type: media.media_type,
            media_subtype: media.subtype,
            year: media.year,
            duration_ms: media.duration_ms,
            duration_ticks: vlc_tick_from_ms(media.duration_ms),
            play_count: media.play_count,
            progress: media.progress,
            title: media.title.clone(),
            filename: media.filename.clone(),
            small_artwork_generated,
            small_artwork_mrl: media.small_artwork_mrl.clone(),
            primary_actionable_detail: is_album_track,
            secondary_actionable_detail: is_album_track,
            favorited: media.is_favorite,
        })
    }
}

impl VlcMediaLibraryItem for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }
}

/// Ports `+[NSArray(VLCAdditions) arrayFromVlcMediaList:]`.
///
/// Returns `None` when `media_list` is `None` (equivalent to `p_media_list == NULL` returning `nil`).
/// Allocates capacity for `media_list.len()` elements and skips any entries whose initialization
/// yields `None`.
pub fn array_from_vlc_media_list(
    media_list: Option<&VlcMlMediaList>,
) -> Option<Vec<VlcMediaLibraryMediaItem>> {
    let list = media_list?;
    let mut mutable_array = Vec::with_capacity(list.len());
    for entry in &list.items {
        if let Some(media_item) = VlcMediaLibraryMediaItem::init_with_media_item(entry.as_ref()) {
            mutable_array.push(media_item);
        }
    }
    Some(mutable_array)
}

/// Ports `-[NSArray(VLCAdditions) indexOfMediaLibraryItem:]` returning an idiomatic `Option<usize>`.
///
/// Finds the first item in `items` whose `library_id()` equals `target.library_id()`.
pub fn index_of_media_library_item<T, U>(items: &[T], target: &U) -> Option<usize>
where
    T: VlcMediaLibraryItem,
    U: VlcMediaLibraryItem + ?Sized,
{
    let target_id = target.library_id();
    items.iter().position(|item| item.library_id() == target_id)
}

/// Ports `-[NSArray(VLCAdditions) indexOfMediaLibraryItem:]` with Objective-C `NSInteger` / `NSNotFound`
/// return semantics.
pub fn index_of_media_library_item_ns<T, U>(items: &[T], target: &U) -> isize
where
    T: VlcMediaLibraryItem,
    U: VlcMediaLibraryItem + ?Sized,
{
    match index_of_media_library_item(items, target) {
        Some(idx) => isize::try_from(idx).unwrap_or(NS_NOT_FOUND),
        None => NS_NOT_FOUND,
    }
}

/// Extension trait mirroring `NSArray (VLCAdditions)` methods on slices and vectors.
pub trait VlcArrayAdditions<T: VlcMediaLibraryItem> {
    /// Returns the index of the first item matching `media_library_item.library_id()`,
    /// or `None` if absent.
    fn index_of_media_library_item<U>(&self, media_library_item: &U) -> Option<usize>
    where
        U: VlcMediaLibraryItem + ?Sized;

    /// Returns the index as `isize`, or `NS_NOT_FOUND` if absent.
    fn index_of_media_library_item_ns<U>(&self, media_library_item: &U) -> isize
    where
        U: VlcMediaLibraryItem + ?Sized;
}

impl<T: VlcMediaLibraryItem> VlcArrayAdditions<T> for [T] {
    fn index_of_media_library_item<U>(&self, media_library_item: &U) -> Option<usize>
    where
        U: VlcMediaLibraryItem + ?Sized,
    {
        index_of_media_library_item(self, media_library_item)
    }

    fn index_of_media_library_item_ns<U>(&self, media_library_item: &U) -> isize
    where
        U: VlcMediaLibraryItem + ?Sized,
    {
        index_of_media_library_item_ns(self, media_library_item)
    }
}

impl<T: VlcMediaLibraryItem> VlcArrayAdditions<T> for Vec<T> {
    fn index_of_media_library_item<U>(&self, media_library_item: &U) -> Option<usize>
    where
        U: VlcMediaLibraryItem + ?Sized,
    {
        index_of_media_library_item(self.as_slice(), media_library_item)
    }

    fn index_of_media_library_item_ns<U>(&self, media_library_item: &U) -> isize
    where
        U: VlcMediaLibraryItem + ?Sized,
    {
        index_of_media_library_item_ns(self.as_slice(), media_library_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct DummyLibraryItem {
        id: i64,
    }

    impl VlcMediaLibraryItem for DummyLibraryItem {
        fn library_id(&self) -> i64 {
            self.id
        }
    }

    fn sample_media(id: i64, title: &str, subtype: VlcMlMediaSubtype, duration_ms: i64) -> VlcMlMedia {
        VlcMlMedia {
            id,
            media_type: VlcMlMediaType::Audio,
            subtype,
            year: 2024,
            duration_ms,
            play_count: 1,
            progress: 0.5,
            title: title.to_string(),
            filename: format!("{title}.flac"),
            small_artwork_mrl: Some(format!("file:///art/{id}.jpg")),
            is_favorite: false,
            is_public: true,
        }
    }

    #[test]
    fn array_from_null_media_list_returns_none() {
        assert!(array_from_vlc_media_list(None).is_none());
    }

    #[test]
    fn array_from_vlc_media_list_skips_nil_and_preserves_order() {
        let list = VlcMlMediaList::from_optional_media([
            Some(sample_media(10, "Track A", VlcMlMediaSubtype::AlbumTrack, 1_500)),
            None,
            Some(sample_media(20, "Movie B", VlcMlMediaSubtype::Movie, 90_000)),
        ]);

        let items = array_from_vlc_media_list(Some(&list)).expect("non-null list yields vec");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].library_id(), 10);
        assert_eq!(items[0].duration_ticks, vlc_tick_from_ms(1_500));
        assert!(items[0].primary_actionable_detail);
        assert!(items[0].secondary_actionable_detail);
        assert!(items[0].small_artwork_generated);

        assert_eq!(items[1].library_id(), 20);
        assert!(!items[1].primary_actionable_detail);
        assert!(!items[1].secondary_actionable_detail);
    }

    #[test]
    fn index_of_media_library_item_matches_by_library_id() {
        let list = VlcMlMediaList::from_media([
            sample_media(101, "Alpha", VlcMlMediaSubtype::Unknown, 1_000),
            sample_media(202, "Beta", VlcMlMediaSubtype::AlbumTrack, 2_000),
            sample_media(202, "Beta Duplicate", VlcMlMediaSubtype::AlbumTrack, 3_000),
        ]);
        let items = array_from_vlc_media_list(Some(&list)).unwrap();

        let target_present = DummyLibraryItem { id: 202 };
        let target_missing = DummyLibraryItem { id: 999 };

        assert_eq!(items.index_of_media_library_item(&target_present), Some(1));
        assert_eq!(items.index_of_media_library_item_ns(&target_present), 1);
        assert_eq!(items.index_of_media_library_item(&target_missing), None);
        assert_eq!(items.index_of_media_library_item_ns(&target_missing), NS_NOT_FOUND);
    }
}
