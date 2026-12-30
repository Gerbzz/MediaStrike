//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/ID3Pictures.h`.
//!
//! ID3v2 APIC picture type definitions and cover art preference scoring table
//! (ID3v2.4.0 frames specification).
//!
//! Upstream provenance:
//! - Source: `modules/meta_engine/ID3Pictures.h`
//! - Copyright (C) 2016-2024 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Other.
pub const ID3_PICTURE_OTHER: usize = 0x00;
/// 32x32 PNG image that should be used as the file icon.
pub const ID3_PICTURE_FILE_ICON: usize = 0x01;
/// File icon of a different size or format.
pub const ID3_PICTURE_OTHER_FILE_ICON: usize = 0x02;
/// Front cover image of the album.
pub const ID3_PICTURE_FRONT_COVER: usize = 0x03;
/// Back cover image of the album.
pub const ID3_PICTURE_BACK_COVER: usize = 0x04;
/// Inside leaflet page of the album.
pub const ID3_PICTURE_LEAFLET_PAGE: usize = 0x05;
/// Image from the album itself.
pub const ID3_PICTURE_MEDIA: usize = 0x06;
/// Picture of the lead artist or soloist.
pub const ID3_PICTURE_LEAD_ARTIST: usize = 0x07;
/// Picture of the artist or performer.
pub const ID3_PICTURE_ARTIST: usize = 0x08;
/// Picture of the conductor.
pub const ID3_PICTURE_CONDUCTOR: usize = 0x09;
/// Picture of the band or orchestra.
pub const ID3_PICTURE_BAND: usize = 0x0A;
/// Picture of the composer.
pub const ID3_PICTURE_COMPOSER: usize = 0x0B;
/// Picture of the lyricist or text writer.
pub const ID3_PICTURE_LYRICIST: usize = 0x0C;
/// Picture of the recording location or studio.
pub const ID3_PICTURE_RECORDING_LOCATION: usize = 0x0D;
/// Picture of the artists during recording.
pub const ID3_PICTURE_DURING_RECORDING: usize = 0x0E;
/// Picture of the artists during performance.
pub const ID3_PICTURE_DURING_PERFORMANCE: usize = 0x0F;
/// Picture from a movie or video related to the track.
pub const ID3_PICTURE_MOVIE_SCREEN_CAPTURE: usize = 0x10;
/// Picture of a large, coloured fish.
pub const ID3_PICTURE_COLORED_FISH: usize = 0x11;
/// Illustration related to the track.
pub const ID3_PICTURE_ILLUSTRATION: usize = 0x12;
/// Logo of the band or performer.
pub const ID3_PICTURE_BAND_LOGO: usize = 0x13;
/// Logo of the publisher (record company).
pub const ID3_PICTURE_PUBLISHER_LOGO: usize = 0x14;
/// Total number of standard ID3v2 picture types.
pub const ID3_PICTURE_COUNT: usize = 0x15;

/// ID3v2 picture type defined by the ID3v2.4.0 APIC frame specification.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum Id3PictureType {
    /// Other (`0x00`).
    Other = ID3_PICTURE_OTHER as u8,
    /// 32x32 PNG image that should be used as the file icon (`0x01`).
    FileIcon = ID3_PICTURE_FILE_ICON as u8,
    /// File icon of a different size or format (`0x02`).
    OtherFileIcon = ID3_PICTURE_OTHER_FILE_ICON as u8,
    /// Front cover image of the album (`0x03`).
    FrontCover = ID3_PICTURE_FRONT_COVER as u8,
    /// Back cover image of the album (`0x04`).
    BackCover = ID3_PICTURE_BACK_COVER as u8,
    /// Inside leaflet page of the album (`0x05`).
    LeafletPage = ID3_PICTURE_LEAFLET_PAGE as u8,
    /// Image from the album itself (`0x06`).
    Media = ID3_PICTURE_MEDIA as u8,
    /// Picture of the lead artist or soloist (`0x07`).
    LeadArtist = ID3_PICTURE_LEAD_ARTIST as u8,
    /// Picture of the artist or performer (`0x08`).
    Artist = ID3_PICTURE_ARTIST as u8,
    /// Picture of the conductor (`0x09`).
    Conductor = ID3_PICTURE_CONDUCTOR as u8,
    /// Picture of the band or orchestra (`0x0A`).
    Band = ID3_PICTURE_BAND as u8,
    /// Picture of the composer (`0x0B`).
    Composer = ID3_PICTURE_COMPOSER as u8,
    /// Picture of the lyricist or text writer (`0x0C`).
    Lyricist = ID3_PICTURE_LYRICIST as u8,
    /// Picture of the recording location or studio (`0x0D`).
    RecordingLocation = ID3_PICTURE_RECORDING_LOCATION as u8,
    /// Picture of the artists during recording (`0x0E`).
    DuringRecording = ID3_PICTURE_DURING_RECORDING as u8,
    /// Picture of the artists during performance (`0x0F`).
    DuringPerformance = ID3_PICTURE_DURING_PERFORMANCE as u8,
    /// Picture from a movie or video related to the track (`0x10`).
    MovieScreenCapture = ID3_PICTURE_MOVIE_SCREEN_CAPTURE as u8,
    /// Picture of a large, coloured fish (`0x11`).
    ColoredFish = ID3_PICTURE_COLORED_FISH as u8,
    /// Illustration related to the track (`0x12`).
    Illustration = ID3_PICTURE_ILLUSTRATION as u8,
    /// Logo of the band or performer (`0x13`).
    BandLogo = ID3_PICTURE_BAND_LOGO as u8,
    /// Logo of the publisher (record company) (`0x14`).
    PublisherLogo = ID3_PICTURE_PUBLISHER_LOGO as u8,
}

impl Id3PictureType {
    /// Total number of standard ID3v2 picture types.
    pub const COUNT: usize = ID3_PICTURE_COUNT;

    /// Converts a raw ID3v2 picture type byte into [`Id3PictureType`], if valid.
    pub const fn from_code(code: u8) -> Option<Self> {
        match code as usize {
            ID3_PICTURE_OTHER => Some(Self::Other),
            ID3_PICTURE_FILE_ICON => Some(Self::FileIcon),
            ID3_PICTURE_OTHER_FILE_ICON => Some(Self::OtherFileIcon),
            ID3_PICTURE_FRONT_COVER => Some(Self::FrontCover),
            ID3_PICTURE_BACK_COVER => Some(Self::BackCover),
            ID3_PICTURE_LEAFLET_PAGE => Some(Self::LeafletPage),
            ID3_PICTURE_MEDIA => Some(Self::Media),
            ID3_PICTURE_LEAD_ARTIST => Some(Self::LeadArtist),
            ID3_PICTURE_ARTIST => Some(Self::Artist),
            ID3_PICTURE_CONDUCTOR => Some(Self::Conductor),
            ID3_PICTURE_BAND => Some(Self::Band),
            ID3_PICTURE_COMPOSER => Some(Self::Composer),
            ID3_PICTURE_LYRICIST => Some(Self::Lyricist),
            ID3_PICTURE_RECORDING_LOCATION => Some(Self::RecordingLocation),
            ID3_PICTURE_DURING_RECORDING => Some(Self::DuringRecording),
            ID3_PICTURE_DURING_PERFORMANCE => Some(Self::DuringPerformance),
            ID3_PICTURE_MOVIE_SCREEN_CAPTURE => Some(Self::MovieScreenCapture),
            ID3_PICTURE_COLORED_FISH => Some(Self::ColoredFish),
            ID3_PICTURE_ILLUSTRATION => Some(Self::Illustration),
            ID3_PICTURE_BAND_LOGO => Some(Self::BandLogo),
            ID3_PICTURE_PUBLISHER_LOGO => Some(Self::PublisherLogo),
            _ => None,
        }
    }

    /// Parses a raw ID3v2 picture type byte, returning [`VlcError::InvalidArg`] if out of range.
    pub fn parse(code: u8) -> VlcResult<Self> {
        Self::from_code(code).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown ID3 picture type code: 0x{code:02x}"))
        })
    }

    /// Returns the raw ID3v2 picture type byte (`0x00..=0x14`).
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Returns VLC's preferred cover art score for this picture type.
    pub const fn cover_score(self) -> u8 {
        ID3V2_COVER_SCORES[self as usize]
    }

    /// Returns the human-readable description matching the upstream header comments.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Other => "Other",
            Self::FileIcon => "32x32 PNG image that should be used as the file icon",
            Self::OtherFileIcon => "File icon of a different size or format",
            Self::FrontCover => "Front cover image of the album",
            Self::BackCover => "Back cover image of the album",
            Self::LeafletPage => "Inside leaflet page of the album",
            Self::Media => "Image from the album itself",
            Self::LeadArtist => "Picture of the lead artist or soloist",
            Self::Artist => "Picture of the artist or performer",
            Self::Conductor => "Picture of the conductor",
            Self::Band => "Picture of the band or orchestra",
            Self::Composer => "Picture of the composer",
            Self::Lyricist => "Picture of the lyricist or text writer",
            Self::RecordingLocation => "Picture of the recording location or studio",
            Self::DuringRecording => "Picture of the artists during recording",
            Self::DuringPerformance => "Picture of the artists during performance",
            Self::MovieScreenCapture => "Picture from a movie or video related to the track",
            Self::ColoredFish => "Picture of a large, coloured fish",
            Self::Illustration => "Illustration related to the track",
            Self::BandLogo => "Logo of the band or performer",
            Self::PublisherLogo => "Logo of the publisher (record company)",
        }
    }
}

impl TryFrom<u8> for Id3PictureType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<Id3PictureType> for u8 {
    fn from(value: Id3PictureType) -> Self {
        value as u8
    }
}

/// Preferred type of image scoring table for the 21 picture types defined in ID3v2.
///
/// Indexed by `ID3_PICTURE_*` (`0x00..=0x14`). Higher scores indicate stronger preference
/// when selecting cover art.
pub const ID3V2_COVER_SCORES: [u8; ID3_PICTURE_COUNT] = [
    0,  // ID3_PICTURE_OTHER (0x00)
    1,  // ID3_PICTURE_FILE_ICON (0x01)
    4,  // ID3_PICTURE_OTHER_FILE_ICON (0x02)
    20, // ID3_PICTURE_FRONT_COVER (0x03)
    19, // ID3_PICTURE_BACK_COVER (0x04)
    13, // ID3_PICTURE_LEAFLET_PAGE (0x05)
    18, // ID3_PICTURE_MEDIA (0x06)
    17, // ID3_PICTURE_LEAD_ARTIST (0x07)
    16, // ID3_PICTURE_ARTIST (0x08)
    14, // ID3_PICTURE_CONDUCTOR (0x09)
    15, // ID3_PICTURE_BAND (0x0A)
    9,  // ID3_PICTURE_COMPOSER (0x0B)
    8,  // ID3_PICTURE_LYRICIST (0x0C)
    7,  // ID3_PICTURE_RECORDING_LOCATION (0x0D)
    10, // ID3_PICTURE_DURING_RECORDING (0x0E)
    11, // ID3_PICTURE_DURING_PERFORMANCE (0x0F)
    6,  // ID3_PICTURE_MOVIE_SCREEN_CAPTURE (0x10)
    1,  // ID3_PICTURE_COLORED_FISH (0x11)
    12, // ID3_PICTURE_ILLUSTRATION (0x12)
    3,  // ID3_PICTURE_BAND_LOGO (0x13)
    2,  // ID3_PICTURE_PUBLISHER_LOGO (0x14)
];

/// Upstream C symbol alias for [`ID3V2_COVER_SCORES`].
#[allow(non_upper_case_globals)]
pub const ID3v2_cover_scores: [u8; ID3_PICTURE_COUNT] = ID3V2_COVER_SCORES;

const _: () = assert!(
    ID3V2_COVER_SCORES.len() == ID3_PICTURE_COUNT,
    "mismatched scoring table size"
);

/// Looks up the cover preference score for a raw ID3v2 picture type code.
///
/// Returns `None` if `picture_type >= ID3_PICTURE_COUNT as u8`.
pub const fn id3v2_cover_score(picture_type: u8) -> Option<u8> {
    let idx = picture_type as usize;
    if idx < ID3_PICTURE_COUNT {
        Some(ID3V2_COVER_SCORES[idx])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_scoring_table() {
        assert_eq!(ID3_PICTURE_COUNT, 21);
        assert_eq!(ID3V2_COVER_SCORES.len(), ID3_PICTURE_COUNT);
        assert_eq!(ID3v2_cover_scores, ID3V2_COVER_SCORES);

        let expected: [(usize, u8); 21] = [
            (ID3_PICTURE_OTHER, 0),
            (ID3_PICTURE_FILE_ICON, 1),
            (ID3_PICTURE_OTHER_FILE_ICON, 4),
            (ID3_PICTURE_FRONT_COVER, 20),
            (ID3_PICTURE_BACK_COVER, 19),
            (ID3_PICTURE_LEAFLET_PAGE, 13),
            (ID3_PICTURE_MEDIA, 18),
            (ID3_PICTURE_LEAD_ARTIST, 17),
            (ID3_PICTURE_ARTIST, 16),
            (ID3_PICTURE_CONDUCTOR, 14),
            (ID3_PICTURE_BAND, 15),
            (ID3_PICTURE_COMPOSER, 9),
            (ID3_PICTURE_LYRICIST, 8),
            (ID3_PICTURE_RECORDING_LOCATION, 7),
            (ID3_PICTURE_DURING_RECORDING, 10),
            (ID3_PICTURE_DURING_PERFORMANCE, 11),
            (ID3_PICTURE_MOVIE_SCREEN_CAPTURE, 6),
            (ID3_PICTURE_COLORED_FISH, 1),
            (ID3_PICTURE_ILLUSTRATION, 12),
            (ID3_PICTURE_BAND_LOGO, 3),
            (ID3_PICTURE_PUBLISHER_LOGO, 2),
        ];

        for (idx, score) in expected {
            assert_eq!(ID3V2_COVER_SCORES[idx], score);
        }
    }

    #[test]
    fn test_cover_score_preference_order() {
        assert!(
            Id3PictureType::FrontCover.cover_score() > Id3PictureType::BackCover.cover_score()
        );
        assert!(Id3PictureType::BackCover.cover_score() > Id3PictureType::Media.cover_score());
        assert!(Id3PictureType::Media.cover_score() > Id3PictureType::LeadArtist.cover_score());
        assert!(Id3PictureType::Band.cover_score() > Id3PictureType::Conductor.cover_score());
        assert!(
            Id3PictureType::BandLogo.cover_score() > Id3PictureType::PublisherLogo.cover_score()
        );
        assert_eq!(
            Id3PictureType::FileIcon.cover_score(),
            Id3PictureType::ColoredFish.cover_score()
        );
        assert_eq!(Id3PictureType::Other.cover_score(), 0);
    }

    #[test]
    fn test_enum_roundtrip_and_invalid_codes() {
        for code in 0..(ID3_PICTURE_COUNT as u8) {
            let pic = Id3PictureType::from_code(code).expect("valid picture type code");
            assert_eq!(pic.code(), code);
            assert_eq!(u8::from(pic), code);
            assert_eq!(Id3PictureType::try_from(code).unwrap(), pic);
            assert!(!pic.description().is_empty());
        }

        assert_eq!(Id3PictureType::from_code(ID3_PICTURE_COUNT as u8), None);
        assert_eq!(Id3PictureType::from_code(0xFF), None);
        assert!(matches!(
            Id3PictureType::try_from(0x15),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_id3v2_cover_score_lookup() {
        assert_eq!(id3v2_cover_score(ID3_PICTURE_FRONT_COVER as u8), Some(20));
        assert_eq!(id3v2_cover_score(ID3_PICTURE_OTHER as u8), Some(0));
        assert_eq!(id3v2_cover_score(ID3_PICTURE_PUBLISHER_LOGO as u8), Some(2));
        assert_eq!(id3v2_cover_score(ID3_PICTURE_COUNT as u8), None);
        assert_eq!(id3v2_cover_score(u8::MAX), None);
    }
}
