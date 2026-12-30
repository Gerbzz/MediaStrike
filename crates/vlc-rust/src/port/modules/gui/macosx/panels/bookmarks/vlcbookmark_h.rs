//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/bookmarks/VLCBookmark.h`.
//!
//! Upstream source: `modules/gui/macosx/panels/bookmarks/VLCBookmark.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares the `VLCBookmark` model object bridging VLC media library
//! bookmark records (`vlc_ml_bookmark_t` from `<vlc_media_library.h>`) to the
//! macOS bookmarks panel.

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of `vlc_ml_bookmark_t` from `<vlc_media_library.h>`.
///
/// Mirrors the C record passed to `+[VLCBookmark bookmarkWithVlcBookmark:]`:
/// - `i_media_id`: associated media library item identifier.
/// - `i_time`: bookmark timestamp in arbitrary/media units.
/// - `psz_name`: optional bookmark title (`NULL` becomes empty string).
/// - `psz_description`: optional bookmark description (`NULL` becomes empty string).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlBookmarkT {
    pub i_media_id: i64,
    pub i_time: i64,
    pub psz_name: Option<String>,
    pub psz_description: Option<String>,
}

impl VlcMlBookmarkT {
    /// Creates a new media library bookmark record.
    pub fn new(
        media_id: i64,
        time: i64,
        name: Option<String>,
        description: Option<String>,
    ) -> Self {
        Self {
            i_media_id: media_id,
            i_time: time,
            psz_name: name,
            psz_description: description,
        }
    }
}

/// Pure-Rust representation of `@interface VLCBookmark : NSObject<NSCopying>`.
///
/// Holds a bookmark's immutable media library item identifier alongside its
/// mutable timestamp, name, and description. Implements `Clone` to mirror
/// Objective-C `NSCopying`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcBookmark {
    media_library_item_id: i64,
    pub bookmark_time: i64,
    pub bookmark_name: String,
    pub bookmark_description: String,
}

impl VlcBookmark {
    /// Constructs a `VlcBookmark` directly from its field values.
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
    /// Converts `NULL` C strings (`None`) into empty strings matching macOS
    /// `toNSStr(...)` semantics.
    pub fn bookmark_with_vlc_bookmark(vlc_bookmark: &VlcMlBookmarkT) -> Self {
        Self {
            media_library_item_id: vlc_bookmark.i_media_id,
            bookmark_time: vlc_bookmark.i_time,
            bookmark_name: vlc_bookmark.psz_name.clone().unwrap_or_default(),
            bookmark_description: vlc_bookmark.psz_description.clone().unwrap_or_default(),
        }
    }

    /// Mirrors `@property (readonly) int64_t mediaLibraryItemId`.
    pub const fn media_library_item_id(&self) -> i64 {
        self.media_library_item_id
    }

    /// Returns the bookmark time (`@property (readwrite, assign) int64_t bookmarkTime`).
    pub const fn bookmark_time(&self) -> i64 {
        self.bookmark_time
    }

    /// Sets the bookmark time (`@property (readwrite, assign) int64_t bookmarkTime`).
    pub fn set_bookmark_time(&mut self, bookmark_time: i64) {
        self.bookmark_time = bookmark_time;
    }

    /// Returns the bookmark name (`@property (readwrite) NSString *bookmarkName`).
    pub fn bookmark_name(&self) -> &str {
        &self.bookmark_name
    }

    /// Sets the bookmark name (`@property (readwrite) NSString *bookmarkName`).
    pub fn set_bookmark_name(&mut self, bookmark_name: impl Into<String>) {
        self.bookmark_name = bookmark_name.into();
    }

    /// Returns the bookmark description (`@property (readwrite) NSString *bookmarkDescription`).
    pub fn bookmark_description(&self) -> &str {
        &self.bookmark_description
    }

    /// Sets the bookmark description (`@property (readwrite) NSString *bookmarkDescription`).
    pub fn set_bookmark_description(&mut self, bookmark_description: impl Into<String>) {
        self.bookmark_description = bookmark_description.into();
    }

    /// Mirrors `-[VLCBookmark copyWithZone:]` from `<NSCopying>`.
    pub fn copy_bookmark(&self) -> Self {
        self.clone()
    }

    /// Converts this bookmark back into a `VlcMlBookmarkT` media library record.
    pub fn to_vlc_bookmark(&self) -> VlcMlBookmarkT {
        VlcMlBookmarkT {
            i_media_id: self.media_library_item_id,
            i_time: self.bookmark_time,
            psz_name: Some(self.bookmark_name.clone()),
            psz_description: Some(self.bookmark_description.clone()),
        }
    }
}

impl From<VlcMlBookmarkT> for VlcBookmark {
    fn from(value: VlcMlBookmarkT) -> Self {
        Self {
            media_library_item_id: value.i_media_id,
            bookmark_time: value.i_time,
            bookmark_name: value.psz_name.unwrap_or_default(),
            bookmark_description: value.psz_description.unwrap_or_default(),
        }
    }
}

impl From<&VlcMlBookmarkT> for VlcBookmark {
    fn from(value: &VlcMlBookmarkT) -> Self {
        Self::bookmark_with_vlc_bookmark(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_with_vlc_bookmark_populates_all_properties() {
        let raw = VlcMlBookmarkT::new(
            42,
            125_000,
            Some("Opening Scene".to_string()),
            Some("Main title sequence".to_string()),
        );

        let bookmark = VlcBookmark::bookmark_with_vlc_bookmark(&raw);
        assert_eq!(bookmark.media_library_item_id(), 42);
        assert_eq!(bookmark.bookmark_time(), 125_000);
        assert_eq!(bookmark.bookmark_name(), "Opening Scene");
        assert_eq!(bookmark.bookmark_description(), "Main title sequence");
    }

    #[test]
    fn null_c_strings_map_to_empty_strings() {
        let raw = VlcMlBookmarkT::new(7, 0, None, None);
        let bookmark = VlcBookmark::from(raw);

        assert_eq!(bookmark.media_library_item_id(), 7);
        assert_eq!(bookmark.bookmark_time, 0);
        assert_eq!(bookmark.bookmark_name, "");
        assert_eq!(bookmark.bookmark_description, "");
    }

    #[test]
    fn copying_produces_independent_editable_bookmark() {
        let original = VlcBookmark::new(99, 10_000, "Chapter 1", "Intro");
        let mut copy = original.copy_bookmark();

        copy.set_bookmark_time(20_000);
        copy.set_bookmark_name("Chapter 2");
        copy.set_bookmark_description("Edited copy");

        assert_eq!(original.media_library_item_id(), 99);
        assert_eq!(original.bookmark_time(), 10_000);
        assert_eq!(original.bookmark_name(), "Chapter 1");
        assert_eq!(original.bookmark_description(), "Intro");

        assert_eq!(copy.media_library_item_id(), 99);
        assert_eq!(copy.bookmark_time(), 20_000);
        assert_eq!(copy.bookmark_name(), "Chapter 2");
        assert_eq!(copy.bookmark_description(), "Edited copy");
    }

    #[test]
    fn round_trip_to_vlc_bookmark_preserves_fields() {
        let bookmark = VlcBookmark::new(15, 55_500, "Climax", "Key scene");
        let raw = bookmark.to_vlc_bookmark();
        let restored = VlcBookmark::from(&raw);

        assert_eq!(restored, bookmark);
        assert_eq!(raw.i_media_id, 15);
        assert_eq!(raw.i_time, 55_500);
        assert_eq!(raw.psz_name.as_deref(), Some("Climax"));
        assert_eq!(raw.psz_description.as_deref(), Some("Key scene"));
    }
}
