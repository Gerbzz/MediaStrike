//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibrarySegmentBookmarkedLocation.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibrarySegmentBookmarkedLocation.h`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Numeric segment identifier matching upstream `VLCLibrarySegmentType`
/// (`NS_ENUM(NSInteger, VLCLibrarySegmentType)` in `VLCLibrarySegment.h`).
///
/// Window restoration persists these numeric discriminants; values `14` and `15`
/// are intentionally unassigned (previously belonging to Groups).
#[repr(isize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum VLCLibrarySegmentType {
    LowSentinelSegment = -1,
    HomeSegment = 0,
    FavoritesSegment = 1,
    HeaderSegment = 2,
    VideoSegment = 3,
    ShowsVideoSubSegment = 4,
    MoviesVideoSubSegment = 5,
    MusicSegment = 6,
    ArtistsMusicSubSegment = 7,
    AlbumsMusicSubSegment = 8,
    SongsMusicSubSegment = 9,
    GenresMusicSubSegment = 10,
    PlaylistsSegment = 11,
    PlaylistsMusicOnlyPlaylistsSubSegment = 12,
    PlaylistsVideoOnlyPlaylistsSubSegment = 13,
    BrowseSegment = 16,
    BrowseBookmarkedLocationSubSegment = 17,
    StreamsSegment = 18,
    HistorySegment = 19,
    SearchSegment = 20,
    HighSentinelSegment = 21,
}

impl VLCLibrarySegmentType {
    /// Converts a persisted integer discriminant back into `VLCLibrarySegmentType`.
    pub fn from_raw(value: isize) -> VlcResult<Self> {
        match value {
            -1 => Ok(Self::LowSentinelSegment),
            0 => Ok(Self::HomeSegment),
            1 => Ok(Self::FavoritesSegment),
            2 => Ok(Self::HeaderSegment),
            3 => Ok(Self::VideoSegment),
            4 => Ok(Self::ShowsVideoSubSegment),
            5 => Ok(Self::MoviesVideoSubSegment),
            6 => Ok(Self::MusicSegment),
            7 => Ok(Self::ArtistsMusicSubSegment),
            8 => Ok(Self::AlbumsMusicSubSegment),
            9 => Ok(Self::SongsMusicSubSegment),
            10 => Ok(Self::GenresMusicSubSegment),
            11 => Ok(Self::PlaylistsSegment),
            12 => Ok(Self::PlaylistsMusicOnlyPlaylistsSubSegment),
            13 => Ok(Self::PlaylistsVideoOnlyPlaylistsSubSegment),
            16 => Ok(Self::BrowseSegment),
            17 => Ok(Self::BrowseBookmarkedLocationSubSegment),
            18 => Ok(Self::StreamsSegment),
            19 => Ok(Self::HistorySegment),
            20 => Ok(Self::SearchSegment),
            21 => Ok(Self::HighSentinelSegment),
            other => Err(VlcError::InvalidArg(format!(
                "unknown VLCLibrarySegmentType discriminant: {other}"
            ))),
        }
    }

    /// Returns the underlying integer discriminant used for persistence.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Returns `true` if this segment type represents a bookmarked browse location.
    pub const fn is_bookmarked_location(self) -> bool {
        matches!(self, Self::BrowseBookmarkedLocationSubSegment)
    }
}

impl TryFrom<isize> for VLCLibrarySegmentType {
    type Error = VlcError;

    fn try_from(value: isize) -> Result<Self, Self::Error> {
        Self::from_raw(value)
    }
}

impl From<VLCLibrarySegmentType> for isize {
    fn from(value: VLCLibrarySegmentType) -> Self {
        value.as_raw()
    }
}

/// Immutable descriptor for a bookmarked location in the macOS library sidebar.
///
/// Mirrors `@interface VLCLibrarySegmentBookmarkedLocation : NSObject` with
/// readonly properties `segmentType`, `name`, and `mrl`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VLCLibrarySegmentBookmarkedLocation {
    segment_type: VLCLibrarySegmentType,
    name: String,
    mrl: String,
}

impl VLCLibrarySegmentBookmarkedLocation {
    /// Designated initializer matching
    /// `- (instancetype)initWithSegmentType:(VLCLibrarySegmentType)segmentType name:(NSString *)name mrl:(NSString *)mrl`.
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

    /// Idiomatic Rust constructor alias for [`Self::init_with_segment_type`].
    pub fn new(
        segment_type: VLCLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self::init_with_segment_type(segment_type, name, mrl)
    }

    /// Validated constructor that rejects sentinel segment types or empty `name`/`mrl`.
    pub fn try_new(
        segment_type: VLCLibrarySegmentType,
        name: impl Into<String>,
        mrl: impl Into<String>,
    ) -> VlcResult<Self> {
        if matches!(
            segment_type,
            VLCLibrarySegmentType::LowSentinelSegment | VLCLibrarySegmentType::HighSentinelSegment
        ) {
            return Err(VlcError::InvalidArg(format!(
                "sentinel segment type {:?} cannot be used for a bookmarked location",
                segment_type
            )));
        }

        let name = name.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "bookmarked location name must not be empty".to_string(),
            ));
        }

        let mrl = mrl.into();
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "bookmarked location mrl must not be empty".to_string(),
            ));
        }

        Ok(Self {
            segment_type,
            name,
            mrl,
        })
    }

    /// Readonly `segmentType` property.
    pub const fn segment_type(&self) -> VLCLibrarySegmentType {
        self.segment_type
    }

    /// Readonly `name` property.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Readonly `mrl` property.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }
}

impl fmt::Display for VLCLibrarySegmentBookmarkedLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({:?}: {})",
            self.name, self.segment_type, self.mrl
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_readonly_getters() {
        let loc = VLCLibrarySegmentBookmarkedLocation::init_with_segment_type(
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment,
            "Movies",
            "file:///Users/alice/Movies",
        );

        assert_eq!(
            loc.segment_type(),
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment
        );
        assert!(loc.segment_type().is_bookmarked_location());
        assert_eq!(loc.name(), "Movies");
        assert_eq!(loc.mrl(), "file:///Users/alice/Movies");
    }

    #[test]
    fn segment_type_discriminants_and_gaps() {
        assert_eq!(VLCLibrarySegmentType::LowSentinelSegment.as_raw(), -1);
        assert_eq!(VLCLibrarySegmentType::HomeSegment.as_raw(), 0);
        assert_eq!(
            VLCLibrarySegmentType::PlaylistsVideoOnlyPlaylistsSubSegment.as_raw(),
            13
        );
        assert_eq!(VLCLibrarySegmentType::BrowseSegment.as_raw(), 16);
        assert_eq!(
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment.as_raw(),
            17
        );
        assert_eq!(VLCLibrarySegmentType::HighSentinelSegment.as_raw(), 21);

        assert_eq!(
            VLCLibrarySegmentType::from_raw(17),
            Ok(VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment)
        );
        assert!(matches!(
            VLCLibrarySegmentType::from_raw(14),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VLCLibrarySegmentType::from_raw(15),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn try_new_validation_and_display() {
        assert!(matches!(
            VLCLibrarySegmentBookmarkedLocation::try_new(
                VLCLibrarySegmentType::LowSentinelSegment,
                "Bad",
                "file:///tmp"
            ),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VLCLibrarySegmentBookmarkedLocation::try_new(
                VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment,
                "",
                "file:///tmp"
            ),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VLCLibrarySegmentBookmarkedLocation::try_new(
                VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment,
                "Music",
                ""
            ),
            Err(VlcError::InvalidArg(_))
        ));

        let valid = VLCLibrarySegmentBookmarkedLocation::try_new(
            VLCLibrarySegmentType::BrowseBookmarkedLocationSubSegment,
            "Music",
            "file:///Users/alice/Music",
        )
        .expect("valid bookmarked location");

        assert_eq!(
            valid.to_string(),
            "Music (BrowseBookmarkedLocationSubSegment: file:///Users/alice/Music)"
        );
    }
}
