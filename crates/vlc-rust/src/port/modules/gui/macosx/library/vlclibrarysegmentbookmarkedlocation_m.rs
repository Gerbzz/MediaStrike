//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibrarySegmentBookmarkedLocation.m`
//! (and its paired interface `VLCLibrarySegmentBookmarkedLocation.h`).
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream license: GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//! See `modules/gui/macosx/library/VLCLibrarySegmentBookmarkedLocation.m` in `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// Segment type identifier mirroring `VLCLibrarySegmentType` (`NS_ENUM(NSInteger, ...)`
/// in `modules/gui/macosx/library/VLCLibrarySegment.h`).
///
/// Window restoration persists these numeric discriminants, including the historical
/// gap at 14 and 15 (formerly belonging to Groups).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(isize)]
pub enum VLCLibrarySegmentType {
    LowSentinelSegment = -1,
    HomeSegmentType = 0,
    FavoritesSegmentType = 1,
    HeaderSegmentType = 2,
    VideoSegmentType = 3,
    ShowsVideoSubSegmentType = 4,
    MoviesVideoSubSegmentType = 5,
    MusicSegmentType = 6,
    ArtistsMusicSubSegmentType = 7,
    AlbumsMusicSubSegmentType = 8,
    SongsMusicSubSegmentType = 9,
    GenresMusicSubSegmentType = 10,
    PlaylistsSegmentType = 11,
    PlaylistsMusicOnlyPlaylistsSubSegmentType = 12,
    PlaylistsVideoOnlyPlaylistsSubSegmentType = 13,
    BrowseSegmentType = 16,
    BrowseBookmarkedLocationSubSegmentType = 17,
    StreamsSegmentType = 18,
    HistorySegmentType = 19,
    SearchSegmentType = 20,
    HighSentinelSegment = 21,
}

impl VLCLibrarySegmentType {
    /// Converts a persisted `NSInteger` discriminant into a `VLCLibrarySegmentType`.
    pub const fn from_raw(raw: isize) -> Option<Self> {
        match raw {
            -1 => Some(Self::LowSentinelSegment),
            0 => Some(Self::HomeSegmentType),
            1 => Some(Self::FavoritesSegmentType),
            2 => Some(Self::HeaderSegmentType),
            3 => Some(Self::VideoSegmentType),
            4 => Some(Self::ShowsVideoSubSegmentType),
            5 => Some(Self::MoviesVideoSubSegmentType),
            6 => Some(Self::MusicSegmentType),
            7 => Some(Self::ArtistsMusicSubSegmentType),
            8 => Some(Self::AlbumsMusicSubSegmentType),
            9 => Some(Self::SongsMusicSubSegmentType),
            10 => Some(Self::GenresMusicSubSegmentType),
            11 => Some(Self::PlaylistsSegmentType),
            12 => Some(Self::PlaylistsMusicOnlyPlaylistsSubSegmentType),
            13 => Some(Self::PlaylistsVideoOnlyPlaylistsSubSegmentType),
            16 => Some(Self::BrowseSegmentType),
            17 => Some(Self::BrowseBookmarkedLocationSubSegmentType),
            18 => Some(Self::StreamsSegmentType),
            19 => Some(Self::HistorySegmentType),
            20 => Some(Self::SearchSegmentType),
            21 => Some(Self::HighSentinelSegment),
            _ => None,
        }
    }

    /// Converts a persisted `NSInteger` discriminant into a `VLCLibrarySegmentType`,
    /// returning `VlcError::InvalidArg` for unrecognized or retired values (such as 14 or 15).
    pub fn try_from_raw(raw: isize) -> VlcResult<Self> {
        Self::from_raw(raw).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLCLibrarySegmentType raw value: {raw}"))
        })
    }

    /// Returns the numeric `NSInteger` discriminant for this segment type.
    pub const fn as_raw(self) -> isize {
        self as isize
    }
}

/// Immutable descriptor for a bookmarked library location in the macOS library sidebar.
///
/// Mirrors `@interface VLCLibrarySegmentBookmarkedLocation : NSObject`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VLCLibrarySegmentBookmarkedLocation {
    segment_type: VLCLibrarySegmentType,
    name: String,
    mrl: String,
}

impl VLCLibrarySegmentBookmarkedLocation {
    /// Initializes a new bookmarked location descriptor.
    ///
    /// Mirrors `-[VLCLibrarySegmentBookmarkedLocation initWithSegmentType:name:mrl:]`.
    pub fn init_with_segment_type(
        segment_type: VLCLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self {
            segment_type,
            name: name.into(),
            mrl: mrl.into(),
        }
    }

    /// Alias for [`Self::init_with_segment_type`].
    pub fn new(
        segment_type: VLCLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self::init_with_segment_type(segment_type, name, mrl)
    }

    /// Returns the readonly `segmentType` property.
    pub const fn segment_type(&self) -> VLCLibrarySegmentType {
        self.segment_type
    }

    /// Returns the readonly `name` property.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the readonly `mrl` property.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }
}

impl fmt::Display for VLCLibrarySegmentBookmarkedLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibrarySegmentBookmarkedLocation(type={}, name={:?}, mrl={:?})",
            self.segment_type.as_raw(),
            self.name,
            self.mrl
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_segment_type_preserves_readonly_properties() {
        let loc = VLCLibrarySegmentBookmarkedLocation::init_with_segment_type(
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType,
            "Movies",
            "file:///Users/vlc/Movies",
        );

        assert_eq!(
            loc.segment_type(),
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType
        );
        assert_eq!(loc.name(), "Movies");
        assert_eq!(loc.mrl(), "file:///Users/vlc/Movies");
    }

    #[test]
    fn new_matches_init_with_segment_type() {
        let a = VLCLibrarySegmentBookmarkedLocation::new(
            VLCLibrarySegmentType::BrowseSegmentType,
            "NAS Share",
            "smb://nas.local/media",
        );
        let b = VLCLibrarySegmentBookmarkedLocation::init_with_segment_type(
            VLCLibrarySegmentType::BrowseSegmentType,
            "NAS Share",
            "smb://nas.local/media",
        );

        assert_eq!(a, b);
    }

    #[test]
    fn segment_type_raw_roundtrip_and_retired_gap() {
        assert_eq!(
            VLCLibrarySegmentType::try_from_raw(16),
            Ok(VLCLibrarySegmentType::BrowseSegmentType)
        );
        assert_eq!(
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegmentType.as_raw(),
            17
        );
        assert_eq!(VLCLibrarySegmentType::LowSentinelSegment.as_raw(), -1);
        assert_eq!(VLCLibrarySegmentType::HighSentinelSegment.as_raw(), 21);

        // Retired Groups segment IDs 14 and 15 must not decode as valid variants.
        assert!(matches!(
            VLCLibrarySegmentType::try_from_raw(14),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VLCLibrarySegmentType::try_from_raw(15),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn display_formatting_includes_type_name_and_mrl() {
        let loc = VLCLibrarySegmentBookmarkedLocation::new(
            VLCLibrarySegmentType::StreamsSegmentType,
            "Radio",
            "https://example.org/stream.mp3",
        );
        let rendered = loc.to_string();
        assert!(rendered.contains("type=18"));
        assert!(rendered.contains("Radio"));
        assert!(rendered.contains("https://example.org/stream.mp3"));
    }
}
