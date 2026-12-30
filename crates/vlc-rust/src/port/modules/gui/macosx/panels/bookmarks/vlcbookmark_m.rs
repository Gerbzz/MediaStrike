//! Pure-Rust port of `modules/gui/macosx/panels/bookmarks/VLCBookmark.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/panels/bookmarks/VLCBookmark.m` (and `VLCBookmark.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Models `VLCBookmark`, a copyable Cocoa data object wrapping a media library
//! bookmark (`vlc_ml_bookmark_t`) with a read-only `mediaLibraryItemId` and
//! mutable `bookmarkTime`, `bookmarkName`, and `bookmarkDescription` properties.

use std::fmt;

use crate::prelude::*;

/// Converts an optional UTF-8 C string (`const char * _Nullable`) to an owned
/// [`String`], matching VLC macOS's `toNSStr(str)` helper (`NULL` becomes `""`).
#[inline]
pub fn to_ns_str(s: Option<&str>) -> String {
    s.unwrap_or("").to_owned()
}

/// Pure-Rust representation of upstream `vlc_ml_bookmark_t` from `include/vlc_media_library.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct VlcMlBookmark {
    /// The associated media ID (`i_media_id`).
    pub i_media_id: i64,
    /// The bookmark time in arbitrary units (milliseconds in macOS UI; `i_time`).
    pub i_time: i64,
    /// The bookmark name (`psz_name`, nullable in C).
    pub psz_name: Option<String>,
    /// The bookmark description (`psz_description`, nullable in C).
    pub psz_description: Option<String>,
}

impl VlcMlBookmark {
    /// Creates a new `vlc_ml_bookmark_t` value.
    pub fn new(
        i_media_id: i64,
        i_time: i64,
        psz_name: Option<impl Into<String>>,
        psz_description: Option<impl Into<String>>,
    ) -> Self {
        Self {
            i_media_id,
            i_time,
            psz_name: psz_name.map(Into::into),
            psz_description: psz_description.map(Into::into),
        }
    }
}

/// Pure-Rust equivalent of `VLCBookmark` (`NSObject<NSCopying>`).
///
/// Preserves upstream property semantics: `media_library_item_id` is read-only
/// after construction, while `bookmark_time`, `bookmark_name`, and
/// `bookmark_description` are read-write, and [`Clone`] mirrors `-copyWithZone:`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct VlcBookmark {
    media_library_item_id: i64,
    /// Bookmark timestamp (`bookmarkTime`, stored in milliseconds in macOS bookmarks UI).
    pub bookmark_time: i64,
    /// Bookmark display name (`bookmarkName`).
    pub bookmark_name: String,
    /// Bookmark description (`bookmarkDescription`).
    pub bookmark_description: String,
}

impl VlcBookmark {
    /// Creates a [`VlcBookmark`] directly from field values.
    pub fn new(
        media_library_item_id: i64,
        bookmark_time: i64,
        bookmark_name: impl Into<String>,
        bookmark_description: impl Into<String>,
    ) -> Self {
        Self {
            media_library_item_id,
            bookmark_time,
            bookmark_name: bookmark_name.into(),
            bookmark_description: bookmark_description.into(),
        }
    }

    /// Mirrors `+[VLCBookmark bookmarkWithVlcBookmark:]`.
    ///
    /// Copies `i_media_id` and `i_time`, and converts nullable `psz_name` and
    /// `psz_description` via [`to_ns_str`] (`None` maps to `""`).
    pub fn bookmark_with_vlc_bookmark(vlc_bookmark: &VlcMlBookmark) -> Self {
        Self {
            media_library_item_id: vlc_bookmark.i_media_id,
            bookmark_time: vlc_bookmark.i_time,
            bookmark_name: to_ns_str(vlc_bookmark.psz_name.as_deref()),
            bookmark_description: to_ns_str(vlc_bookmark.psz_description.as_deref()),
        }
    }

    /// Mirrors `-[VLCBookmark copyWithZone:]` by returning an independent deep copy.
    pub fn copy_with_zone(&self) -> Self {
        Self {
            media_library_item_id: self.media_library_item_id,
            bookmark_time: self.bookmark_time,
            bookmark_name: self.bookmark_name.clone(),
            bookmark_description: self.bookmark_description.clone(),
        }
    }

    /// Returns the read-only associated media library item ID (`mediaLibraryItemId`).
    pub const fn media_library_item_id(&self) -> i64 {
        self.media_library_item_id
    }

    /// Returns the bookmark time (`bookmarkTime`).
    pub const fn bookmark_time(&self) -> i64 {
        self.bookmark_time
    }

    /// Updates the bookmark time (`setBookmarkTime:`).
    pub fn set_bookmark_time(&mut self, bookmark_time: i64) {
        self.bookmark_time = bookmark_time;
    }

    /// Returns the bookmark name (`bookmarkName`).
    pub fn bookmark_name(&self) -> &str {
        &self.bookmark_name
    }

    /// Updates the bookmark name (`setBookmarkName:`).
    pub fn set_bookmark_name(&mut self, bookmark_name: impl Into<String>) {
        self.bookmark_name = bookmark_name.into();
    }

    /// Returns the bookmark description (`bookmarkDescription`).
    pub fn bookmark_description(&self) -> &str {
        &self.bookmark_description
    }

    /// Updates the bookmark description (`setBookmarkDescription:`).
    pub fn set_bookmark_description(&mut self, bookmark_description: impl Into<String>) {
        self.bookmark_description = bookmark_description.into();
    }

    /// Converts `bookmark_time` (milliseconds) into a [`VlcTick`] via [`vlc_tick_from_ms`].
    pub const fn bookmark_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.bookmark_time)
    }

    /// Converts this bookmark back into a [`VlcMlBookmark`] structure.
    pub fn to_vlc_ml_bookmark(&self) -> VlcMlBookmark {
        VlcMlBookmark {
            i_media_id: self.media_library_item_id,
            i_time: self.bookmark_time,
            psz_name: Some(self.bookmark_name.clone()),
            psz_description: Some(self.bookmark_description.clone()),
        }
    }
}

impl From<&VlcMlBookmark> for VlcBookmark {
    fn from(vlc_bookmark: &VlcMlBookmark) -> Self {
        Self::bookmark_with_vlc_bookmark(vlc_bookmark)
    }
}

impl From<VlcMlBookmark> for VlcBookmark {
    fn from(vlc_bookmark: VlcMlBookmark) -> Self {
        Self {
            media_library_item_id: vlc_bookmark.i_media_id,
            bookmark_time: vlc_bookmark.i_time,
            bookmark_name: vlc_bookmark.psz_name.unwrap_or_default(),
            bookmark_description: vlc_bookmark.psz_description.unwrap_or_default(),
        }
    }
}

impl fmt::Display for VlcBookmark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcBookmark(media_id={}, time={}, name={:?})",
            self.media_library_item_id, self.bookmark_time, self.bookmark_name
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_with_vlc_bookmark_populates_fields() {
        let ml_bookmark = VlcMlBookmark::new(
            42,
            12_500,
            Some("Intro"),
            Some("Opening sequence"),
        );

        let bookmark = VlcBookmark::bookmark_with_vlc_bookmark(&ml_bookmark);
        assert_eq!(bookmark.media_library_item_id(), 42);
        assert_eq!(bookmark.bookmark_time(), 12_500);
        assert_eq!(bookmark.bookmark_name(), "Intro");
        assert_eq!(bookmark.bookmark_description(), "Opening sequence");
        assert_eq!(bookmark.bookmark_tick(), vlc_tick_from_ms(12_500));
    }

    #[test]
    fn bookmark_with_null_strings_defaults_to_empty() {
        let ml_bookmark = VlcMlBookmark {
            i_media_id: 7,
            i_time: 0,
            psz_name: None,
            psz_description: None,
        };

        let bookmark = VlcBookmark::bookmark_with_vlc_bookmark(&ml_bookmark);
        assert_eq!(bookmark.media_library_item_id(), 7);
        assert_eq!(bookmark.bookmark_time(), 0);
        assert_eq!(bookmark.bookmark_name(), "");
        assert_eq!(bookmark.bookmark_description(), "");
    }

    #[test]
    fn copy_with_zone_produces_independent_copy() {
        let original = VlcBookmark::new(99, 60_000, "Chapter 1", "First chapter");
        let mut copied = original.copy_with_zone();

        assert_eq!(copied, original);
        assert_eq!(copied.media_library_item_id(), 99);

        copied.set_bookmark_time(75_000);
        copied.set_bookmark_name("Chapter 1 (Edited)");
        copied.set_bookmark_description("Updated notes");

        assert_eq!(original.bookmark_time(), 60_000);
        assert_eq!(original.bookmark_name(), "Chapter 1");
        assert_eq!(original.bookmark_description(), "First chapter");
        assert_eq!(copied.bookmark_time(), 75_000);
        assert_eq!(copied.bookmark_name(), "Chapter 1 (Edited)");
        assert_eq!(copied.bookmark_description(), "Updated notes");
        assert_eq!(copied.media_library_item_id(), 99);
    }

    #[test]
    fn round_trip_to_ml_bookmark_and_from_owned() {
        let ml = VlcMlBookmark::new(101, 3_450, Some("Chorus"), Some("Bridge transition"));
        let bookmark = VlcBookmark::from(ml);
        let round_tripped = bookmark.to_vlc_ml_bookmark();

        assert_eq!(round_tripped.i_media_id, 101);
        assert_eq!(round_tripped.i_time, 3_450);
        assert_eq!(round_tripped.psz_name.as_deref(), Some("Chorus"));
        assert_eq!(
            round_tripped.psz_description.as_deref(),
            Some("Bridge transition")
        );
    }
}
