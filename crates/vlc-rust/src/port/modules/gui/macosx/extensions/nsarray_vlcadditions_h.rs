//! Pure-Rust port of `modules/gui/macosx/extensions/NSArray+VLCAdditions.h`.
//!
//! Upstream source: `videolan/vlc` — `modules/gui/macosx/extensions/NSArray+VLCAdditions.h`
//! Copyright (C) 2024 VLC authors and VideoLAN (Author: Claudio Cambra)
//! Upstream license: GPL-2.0-or-later (GNU General Public License v2.0 or later).
//!
//! Declares the `NSArray (VLCAdditions)` category interface for converting a
//! VLC media library list (`vlc_ml_media_list_t *`) into an array of
//! `VLCMediaLibraryMediaItem` objects and locating items conforming to
//! `VLCMediaLibraryItemProtocol` by `libraryID`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Foundation `NSNotFound` equivalent (`NSIntegerMax`).
pub const NS_NOT_FOUND: isize = isize::MAX;

/// Media item kind mirroring `vlc_ml_media_type_t` from `vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtype,
}

/// Core C media item record mirroring `vlc_ml_media_t` from `vlc_media_library.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMlMediaT {
    pub i_id: i64,
    pub i_type: VlcMlMediaType,
    pub psz_title: String,
    pub i_duration: VlcTick,
    pub i_playcount: u32,
    pub b_is_favorite: bool,
}

impl Default for VlcMlMediaT {
    fn default() -> Self {
        Self {
            i_id: 0,
            i_type: VlcMlMediaType::Unknown,
            psz_title: String::new(),
            i_duration: VLC_TICK_INVALID,
            i_playcount: 0,
            b_is_favorite: false,
        }
    }
}

/// Core C media list record mirroring `vlc_ml_media_list_t` (`i_nb_items`, `p_items`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMediaListT {
    pub p_items: Vec<VlcMlMediaT>,
}

impl VlcMlMediaListT {
    /// Creates a new media list from the provided media records.
    pub fn new(items: Vec<VlcMlMediaT>) -> Self {
        Self { p_items: items }
    }

    /// Returns the number of items (`i_nb_items`).
    pub fn nb_items(&self) -> usize {
        self.p_items.len()
    }

    /// Returns `true` when the list contains no items.
    pub fn is_empty(&self) -> bool {
        self.p_items.is_empty()
    }
}

/// Protocol interface mirroring `@protocol VLCMediaLibraryItemProtocol`
/// from `library/VLCLibraryDataTypes.h`.
pub trait VlcMediaLibraryItemProtocol {
    /// Returns the unique media library identifier (`libraryID`).
    fn library_id(&self) -> i64;
}

/// Pure-Rust representation of `VLCMediaLibraryMediaItem` from
/// `library/VLCLibraryDataTypes.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub media_type: VlcMlMediaType,
    pub title: String,
    pub duration: VlcTick,
    pub play_count: u32,
    pub is_favorite: bool,
}

impl VlcMediaLibraryMediaItem {
    /// Mirrors `-[VLCMediaLibraryMediaItem initWithMediaItem:]`.
    ///
    /// Returns `None` (`nil`) if the media record does not carry a valid positive
    /// library identifier.
    pub fn from_media_item(media: &VlcMlMediaT) -> Option<Self> {
        if media.i_id <= 0 {
            return None;
        }

        Some(Self {
            library_id: media.i_id,
            media_type: media.i_type,
            title: media.psz_title.clone(),
            duration: media.i_duration,
            play_count: media.i_playcount,
            is_favorite: media.b_is_favorite,
        })
    }
}

impl VlcMediaLibraryItemProtocol for VlcMediaLibraryMediaItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }
}

/// Mirrors `+[NSArray(VLCAdditions) arrayFromVlcMediaList:]`.
///
/// Returns `None` (`nil`) when `p_media_list` is `None` (`NULL`). Otherwise
/// constructs a `Vec<VlcMediaLibraryMediaItem>` containing every valid item
/// from `p_media_list->p_items`.
pub fn array_from_vlc_media_list(
    p_media_list: Option<&VlcMlMediaListT>,
) -> Option<Vec<VlcMediaLibraryMediaItem>> {
    let media_list = p_media_list?;
    let mut items = Vec::with_capacity(media_list.p_items.len());
    for raw_item in &media_list.p_items {
        if let Some(media_item) = VlcMediaLibraryMediaItem::from_media_item(raw_item) {
            items.push(media_item);
        }
    }
    Some(items)
}

/// Checked `VlcResult` wrapper around [`array_from_vlc_media_list`].
pub fn try_array_from_vlc_media_list(
    p_media_list: Option<&VlcMlMediaListT>,
) -> VlcResult<Vec<VlcMediaLibraryMediaItem>> {
    array_from_vlc_media_list(p_media_list)
        .ok_or_else(|| VlcError::InvalidArg("null vlc_ml_media_list_t".to_string()))
}

/// Extension trait mirroring `@interface NSArray (VLCAdditions)`.
pub trait NsArrayVlcAdditions {
    /// Mirrors `-[NSArray(VLCAdditions) indexOfMediaLibraryItem:]`, returning
    /// `Some(index)` of the first element whose `library_id()` matches
    /// `media_library_item.library_id()`, or `None` if not present.
    fn index_of_media_library_item<U: VlcMediaLibraryItemProtocol + ?Sized>(
        &self,
        media_library_item: &U,
    ) -> Option<usize>;

    /// Foundation `NSInteger` variant returning [`NS_NOT_FOUND`] when absent.
    fn index_of_media_library_item_ns<U: VlcMediaLibraryItemProtocol + ?Sized>(
        &self,
        media_library_item: &U,
    ) -> isize {
        match self.index_of_media_library_item(media_library_item) {
            Some(idx) => isize::try_from(idx).unwrap_or(NS_NOT_FOUND),
            None => NS_NOT_FOUND,
        }
    }
}

impl<T: VlcMediaLibraryItemProtocol> NsArrayVlcAdditions for [T] {
    fn index_of_media_library_item<U: VlcMediaLibraryItemProtocol + ?Sized>(
        &self,
        media_library_item: &U,
    ) -> Option<usize> {
        let target_id = media_library_item.library_id();
        self.iter()
            .position(|item| item.library_id() == target_id)
    }
}

impl<T: VlcMediaLibraryItemProtocol> NsArrayVlcAdditions for Vec<T> {
    fn index_of_media_library_item<U: VlcMediaLibraryItemProtocol + ?Sized>(
        &self,
        media_library_item: &U,
    ) -> Option<usize> {
        self.as_slice()
            .index_of_media_library_item(media_library_item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestLibraryQueryItem(i64);

    impl VlcMediaLibraryItemProtocol for TestLibraryQueryItem {
        fn library_id(&self) -> i64 {
            self.0
        }
    }

    #[test]
    fn array_from_null_media_list_returns_none_or_err() {
        assert_eq!(array_from_vlc_media_list(None), None);
        assert!(matches!(
            try_array_from_vlc_media_list(None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn array_from_media_list_converts_valid_items_and_skips_invalid() {
        let list = VlcMlMediaListT::new(vec![
            VlcMlMediaT {
                i_id: 101,
                i_type: VlcMlMediaType::Video,
                psz_title: "Clip A".to_string(),
                i_duration: vlc_tick_from_sec(12),
                i_playcount: 3,
                b_is_favorite: true,
            },
            VlcMlMediaT {
                i_id: 0,
                i_type: VlcMlMediaType::Unknown,
                psz_title: "Invalid".to_string(),
                i_duration: VLC_TICK_INVALID,
                i_playcount: 0,
                b_is_favorite: false,
            },
            VlcMlMediaT {
                i_id: 202,
                i_type: VlcMlMediaType::Audio,
                psz_title: "Track B".to_string(),
                i_duration: vlc_tick_from_ms(4500),
                i_playcount: 1,
                b_is_favorite: false,
            },
        ]);

        assert_eq!(list.nb_items(), 3);
        let converted = array_from_vlc_media_list(Some(&list)).expect("non-null list");
        assert_eq!(converted.len(), 2);
        assert_eq!(converted[0].library_id, 101);
        assert_eq!(converted[0].title, "Clip A");
        assert_eq!(converted[0].duration, vlc_tick_from_sec(12));
        assert!(converted[0].is_favorite);
        assert_eq!(converted[1].library_id, 202);
        assert_eq!(converted[1].media_type, VlcMlMediaType::Audio);
    }

    #[test]
    fn index_of_media_library_item_matches_by_library_id() {
        let list = VlcMlMediaListT::new(vec![
            VlcMlMediaT {
                i_id: 10,
                psz_title: "First".to_string(),
                ..VlcMlMediaT::default()
            },
            VlcMlMediaT {
                i_id: 25,
                psz_title: "Second".to_string(),
                ..VlcMlMediaT::default()
            },
            VlcMlMediaT {
                i_id: 40,
                psz_title: "Third".to_string(),
                ..VlcMlMediaT::default()
            },
        ]);
        let items = array_from_vlc_media_list(Some(&list)).unwrap();

        assert_eq!(items.index_of_media_library_item(&TestLibraryQueryItem(25)), Some(1));
        assert_eq!(items.index_of_media_library_item_ns(&TestLibraryQueryItem(25)), 1);
        assert_eq!(items.index_of_media_library_item(&TestLibraryQueryItem(999)), None);
        assert_eq!(
            items.index_of_media_library_item_ns(&TestLibraryQueryItem(999)),
            NS_NOT_FOUND
        );
    }
}
