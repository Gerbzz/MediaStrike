//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryMediaGroupDescriptor.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryMediaGroupDescriptor.h` (~41 LOC)
//! - Companion implementation: `modules/gui/macosx/library/VLCLibraryMediaGroupDescriptor.m`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (upstream macOS interface module; compatible with
//!   VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing)
//!
//! This module provides pure-Rust representations of
//! `VLCMediaLibraryParentGroupType`, Objective-C selector/signature metadata, and
//! `VLCLibraryMediaCollectionViewGroupDescriptor`, which describes a media
//! library collection view section/group and how its backing data is queried
//! from `VLCLibraryModel`.

use std::fmt;

use crate::prelude::*;

/// Parent group classification for media library collection views, mirroring
/// `VLCMediaLibraryParentGroupType` from `library/VLCLibraryDataTypes.h`
/// (extending `enum vlc_ml_parent_type` from `include/vlc_media_library.h`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryParentGroupType {
    /// `VLCMediaLibraryParentGroupTypeUnknown` (`VLC_ML_PARENT_UNKNOWN`).
    #[default]
    Unknown = 0,
    /// `VLCMediaLibraryParentGroupTypeAlbum` (`VLC_ML_PARENT_ALBUM`).
    Album = 1,
    /// `VLCMediaLibraryParentGroupTypeArtist` (`VLC_ML_PARENT_ARTIST`).
    Artist = 2,
    /// `VLCMediaLibraryParentGroupTypeShow` (`VLC_ML_PARENT_SHOW`).
    Show = 3,
    /// `VLCMediaLibraryParentGroupTypeGenre` (`VLC_ML_PARENT_GENRE`).
    Genre = 4,
    /// `VLCMediaLibraryParentGroupTypeGroup` (`VLC_ML_PARENT_GROUP`).
    Group = 5,
    /// `VLCMediaLibraryParentGroupTypeFolder` (`VLC_ML_PARENT_FOLDER`).
    Folder = 6,
    /// `VLCMediaLibraryParentGroupTypePlaylist` (`VLC_ML_PARENT_PLAYLIST`).
    Playlist = 7,
    /// `VLCMediaLibraryParentGroupTypeAudioLibrary`.
    AudioLibrary = 8,
    /// `VLCMediaLibraryParentGroupTypeRecentAudios`.
    RecentAudios = 9,
    /// `VLCMediaLibraryParentGroupTypeRecentVideos`.
    /// Note: Home's video groups are contiguous from `RecentVideos` to `VideoLibrary`.
    RecentVideos = 10,
    /// `VLCMediaLibraryParentGroupTypeVideoLibrary`.
    VideoLibrary = 11,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedVideos`.
    RecentlyAddedVideos = 12,
    /// `VLCMediaLibraryParentGroupTypeRecentlyAddedAudios`.
    RecentlyAddedAudios = 13,
    /// `VLCMediaLibraryParentGroupTypeFavoriteAudios`.
    FavoriteAudios = 14,
    /// `VLCMediaLibraryParentGroupTypeMostPlayedAudios`.
    MostPlayedAudios = 15,
    /// `VLCMediaLibraryParentGroupTypeAllFavorites` (terminal enum value upstream).
    AllFavorites = 16,
}

impl VLCMediaLibraryParentGroupType {
    /// Converts a raw `NSUInteger` discriminant into a [`VLCMediaLibraryParentGroupType`].
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Unknown),
            1 => Some(Self::Album),
            2 => Some(Self::Artist),
            3 => Some(Self::Show),
            4 => Some(Self::Genre),
            5 => Some(Self::Group),
            6 => Some(Self::Folder),
            7 => Some(Self::Playlist),
            8 => Some(Self::AudioLibrary),
            9 => Some(Self::RecentAudios),
            10 => Some(Self::RecentVideos),
            11 => Some(Self::VideoLibrary),
            12 => Some(Self::RecentlyAddedVideos),
            13 => Some(Self::RecentlyAddedAudios),
            14 => Some(Self::FavoriteAudios),
            15 => Some(Self::MostPlayedAudios),
            16 => Some(Self::AllFavorites),
            _ => None,
        }
    }

    /// Returns the numeric discriminant matching the upstream `NSUInteger` enum.
    pub const fn as_raw(self) -> usize {
        self as usize
    }

    /// Returns `true` if this group belongs to the contiguous Home video group range
    /// (`RecentVideos..=VideoLibrary`) documented in `VLCLibraryDataTypes.h`.
    pub const fn is_home_video_group(self) -> bool {
        matches!(self, Self::RecentVideos | Self::VideoLibrary)
    }

    /// Returns `true` if this group type has a defined mapping in
    /// `VLCLibraryMediaCollectionViewGroupDescriptor`.
    pub const fn is_descriptor_supported(self) -> bool {
        matches!(
            self,
            Self::RecentlyAddedVideos
                | Self::RecentlyAddedAudios
                | Self::RecentVideos
                | Self::VideoLibrary
        )
    }
}

impl fmt::Display for VLCMediaLibraryParentGroupType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Unknown => "Unknown",
            Self::Album => "Album",
            Self::Artist => "Artist",
            Self::Show => "Show",
            Self::Genre => "Genre",
            Self::Group => "Group",
            Self::Folder => "Folder",
            Self::Playlist => "Playlist",
            Self::AudioLibrary => "AudioLibrary",
            Self::RecentAudios => "RecentAudios",
            Self::RecentVideos => "RecentVideos",
            Self::VideoLibrary => "VideoLibrary",
            Self::RecentlyAddedVideos => "RecentlyAddedVideos",
            Self::RecentlyAddedAudios => "RecentlyAddedAudios",
            Self::FavoriteAudios => "FavoriteAudios",
            Self::MostPlayedAudios => "MostPlayedAudios",
            Self::AllFavorites => "AllFavorites",
        };
        f.write_str(label)
    }
}

/// Pure-Rust representation of an Objective-C `SEL` selector name.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ObjcSelector(pub &'static str);

impl ObjcSelector {
    /// Creates a selector from a static Objective-C selector name.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    /// Returns the selector name string (e.g. `"listOfRecentlyAddedVideoMedia"`).
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// Returns `true` if the selector string is empty (null/unset selector).
    pub const fn is_empty(self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for ObjcSelector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Pure-Rust representation of Objective-C `NSMethodSignature *` for zero-argument
/// `VLCLibraryModel` data list accessors returning an `NSArray *` object (`"@"`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ObjcMethodSignature {
    /// Selector name for which the signature was resolved.
    pub selector: ObjcSelector,
    /// Objective-C type encoding of the return value (`"@"` for object `NSArray *`).
    pub method_return_type: String,
    /// Objective-C type encodings for implicit arguments (`"@"` for `self`, `":"` for `_cmd`).
    pub argument_types: Vec<String>,
}

impl ObjcMethodSignature {
    /// Resolves the `NSMethodSignature` corresponding to
    /// `[VLCLibraryModel instanceMethodSignatureForSelector:selector]`.
    ///
    /// Returns `None` when `selector` is empty or unrecognized as a `VLCLibraryModel`
    /// data list accessor.
    pub fn for_library_model_selector(selector: ObjcSelector) -> Option<Self> {
        match selector.name() {
            "listOfRecentlyAddedVideoMedia"
            | "listOfRecentlyAddedAudioMedia"
            | "listOfRecentMedia"
            | "listOfVideoMedia" => Some(Self {
                selector,
                method_return_type: "@".to_owned(),
                argument_types: vec!["@".to_owned(), ":".to_owned()],
            }),
            _ => None,
        }
    }

    /// Returns the number of Objective-C arguments (`numberOfArguments`), which is
    /// `2` (`self` and `_cmd`) for zero-parameter instance methods.
    pub fn number_of_arguments(&self) -> usize {
        self.argument_types.len()
    }

    /// Returns the Objective-C return type encoding (`methodReturnType`).
    pub fn method_return_type(&self) -> &str {
        &self.method_return_type
    }

    /// Returns the Objective-C argument type encoding at `index` (`getArgumentTypeAtIndex:`).
    pub fn argument_type_at(&self, index: usize) -> Option<&str> {
        self.argument_types.get(index).map(String::as_str)
    }
}

/// Ordered list of parent group types supported by
/// [`VLCLibraryMediaCollectionViewGroupDescriptor`].
pub const SUPPORTED_DESCRIPTOR_GROUPS: [VLCMediaLibraryParentGroupType; 4] = [
    VLCMediaLibraryParentGroupType::RecentlyAddedVideos,
    VLCMediaLibraryParentGroupType::RecentlyAddedAudios,
    VLCMediaLibraryParentGroupType::RecentVideos,
    VLCMediaLibraryParentGroupType::VideoLibrary,
];

/// Pure-Rust port of `@interface VLCLibraryMediaCollectionViewGroupDescriptor : NSObject`.
///
/// Describes a media library collection view group, including its parent group enum,
/// the `VLCLibraryModel` selector and method signature used to fetch items, display name,
/// and whether the section renders as a horizontal bar collection view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMediaCollectionViewGroupDescriptor {
    group: VLCMediaLibraryParentGroupType,
    library_model_data_selector: Option<ObjcSelector>,
    library_model_data_method_signature: Option<ObjcMethodSignature>,
    name: String,
    is_horizontal_bar_collection_view: bool,
}

impl VLCLibraryMediaCollectionViewGroupDescriptor {
    /// Initializes a group descriptor from a [`VLCMediaLibraryParentGroupType`],
    /// mirroring `- (instancetype)initWithLibraryGroup:(const VLCMediaLibraryParentGroupType)group`.
    ///
    /// Unsupported group values fall back to [`VLCMediaLibraryParentGroupType::Unknown`]
    /// with no selector/signature and an empty name, matching upstream fallback behavior.
    pub fn init_with_library_group(group: VLCMediaLibraryParentGroupType) -> Self {
        let (resolved_group, selector, name, is_horizontal) = match group {
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos => (
                VLCMediaLibraryParentGroupType::RecentlyAddedVideos,
                Some(ObjcSelector::new("listOfRecentlyAddedVideoMedia")),
                "Recently added videos",
                true,
            ),
            VLCMediaLibraryParentGroupType::RecentlyAddedAudios => (
                VLCMediaLibraryParentGroupType::RecentlyAddedAudios,
                Some(ObjcSelector::new("listOfRecentlyAddedAudioMedia")),
                "Recently added music",
                true,
            ),
            VLCMediaLibraryParentGroupType::RecentVideos => (
                VLCMediaLibraryParentGroupType::RecentVideos,
                Some(ObjcSelector::new("listOfRecentMedia")),
                "Recents",
                true,
            ),
            VLCMediaLibraryParentGroupType::VideoLibrary => (
                VLCMediaLibraryParentGroupType::VideoLibrary,
                Some(ObjcSelector::new("listOfVideoMedia")),
                "Library",
                false,
            ),
            _ => (VLCMediaLibraryParentGroupType::Unknown, None, "", false),
        };

        let signature = selector.and_then(ObjcMethodSignature::for_library_model_selector);

        Self {
            group: resolved_group,
            library_model_data_selector: selector,
            library_model_data_method_signature: signature,
            name: name.to_owned(),
            is_horizontal_bar_collection_view: is_horizontal,
        }
    }

    /// Fallible Rust constructor that rejects unsupported [`VLCMediaLibraryParentGroupType`]
    /// variants with [`VlcError::InvalidArg`].
    pub fn try_init_with_library_group(group: VLCMediaLibraryParentGroupType) -> VlcResult<Self> {
        if !group.is_descriptor_supported() {
            return Err(VlcError::InvalidArg(format!(
                "Cannot construct group descriptor from invalid VLCMediaLibraryParentGroupType value: {group}"
            )));
        }
        Ok(Self::init_with_library_group(group))
    }

    /// Returns descriptors for every group type listed in [`SUPPORTED_DESCRIPTOR_GROUPS`].
    pub fn all_supported_descriptors() -> Vec<Self> {
        SUPPORTED_DESCRIPTOR_GROUPS
            .iter()
            .copied()
            .map(Self::init_with_library_group)
            .collect()
    }

    /// Readonly `@property (readonly) VLCMediaLibraryParentGroupType group`.
    pub const fn group(&self) -> VLCMediaLibraryParentGroupType {
        self.group
    }

    /// Readonly `@property (readonly) SEL libraryModelDataSelector`.
    pub const fn library_model_data_selector(&self) -> Option<ObjcSelector> {
        self.library_model_data_selector
    }

    /// Readonly `@property (readonly) NSMethodSignature *libraryModelDataMethodSignature`.
    pub fn library_model_data_method_signature(&self) -> Option<&ObjcMethodSignature> {
        self.library_model_data_method_signature.as_ref()
    }

    /// Readonly `@property (readonly) NSString *name`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Readonly `@property (readonly) BOOL isHorizontalBarCollectionView`.
    pub const fn is_horizontal_bar_collection_view(&self) -> bool {
        self.is_horizontal_bar_collection_view
    }

    /// Returns `true` when this descriptor resolves to a supported library group with
    /// both a selector and a method signature.
    pub fn is_valid(&self) -> bool {
        self.group != VLCMediaLibraryParentGroupType::Unknown
            && self.library_model_data_selector.is_some()
            && self.library_model_data_method_signature.is_some()
    }
}

impl Default for VLCLibraryMediaCollectionViewGroupDescriptor {
    fn default() -> Self {
        Self::init_with_library_group(VLCMediaLibraryParentGroupType::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_group_descriptors_match_upstream_properties() {
        let recently_added_videos = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos,
        );
        assert_eq!(
            recently_added_videos.group(),
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos
        );
        assert_eq!(
            recently_added_videos.library_model_data_selector(),
            Some(ObjcSelector::new("listOfRecentlyAddedVideoMedia"))
        );
        assert_eq!(recently_added_videos.name(), "Recently added videos");
        assert!(recently_added_videos.is_horizontal_bar_collection_view());
        assert!(recently_added_videos.is_valid());

        let recently_added_audios = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(
            VLCMediaLibraryParentGroupType::RecentlyAddedAudios,
        );
        assert_eq!(
            recently_added_audios.library_model_data_selector(),
            Some(ObjcSelector::new("listOfRecentlyAddedAudioMedia"))
        );
        assert_eq!(recently_added_audios.name(), "Recently added music");
        assert!(recently_added_audios.is_horizontal_bar_collection_view());

        let recent_videos = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(
            VLCMediaLibraryParentGroupType::RecentVideos,
        );
        assert_eq!(
            recent_videos.library_model_data_selector(),
            Some(ObjcSelector::new("listOfRecentMedia"))
        );
        assert_eq!(recent_videos.name(), "Recents");
        assert!(recent_videos.is_horizontal_bar_collection_view());

        let video_library = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(
            VLCMediaLibraryParentGroupType::VideoLibrary,
        );
        assert_eq!(
            video_library.library_model_data_selector(),
            Some(ObjcSelector::new("listOfVideoMedia"))
        );
        assert_eq!(video_library.name(), "Library");
        assert!(!video_library.is_horizontal_bar_collection_view());
        assert!(video_library.is_valid());
    }

    #[test]
    fn unsupported_group_falls_back_to_unknown_and_errors_in_try_init() {
        let fallback = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(
            VLCMediaLibraryParentGroupType::Album,
        );
        assert_eq!(fallback.group(), VLCMediaLibraryParentGroupType::Unknown);
        assert_eq!(fallback.library_model_data_selector(), None);
        assert_eq!(fallback.library_model_data_method_signature(), None);
        assert_eq!(fallback.name(), "");
        assert!(!fallback.is_horizontal_bar_collection_view());
        assert!(!fallback.is_valid());

        let err = VLCLibraryMediaCollectionViewGroupDescriptor::try_init_with_library_group(
            VLCMediaLibraryParentGroupType::Playlist,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn parent_group_type_discriminants_and_categories_roundtrip() {
        for raw in 0..=16 {
            let parsed = VLCMediaLibraryParentGroupType::from_raw(raw)
                .expect("every discriminant in 0..=16 must map to a variant");
            assert_eq!(parsed.as_raw(), raw);
        }
        assert_eq!(VLCMediaLibraryParentGroupType::from_raw(17), None);

        assert!(VLCMediaLibraryParentGroupType::RecentVideos.is_home_video_group());
        assert!(VLCMediaLibraryParentGroupType::VideoLibrary.is_home_video_group());
        assert!(!VLCMediaLibraryParentGroupType::AudioLibrary.is_home_video_group());

        let all = VLCLibraryMediaCollectionViewGroupDescriptor::all_supported_descriptors();
        assert_eq!(all.len(), SUPPORTED_DESCRIPTOR_GROUPS.len());
        assert!(all.iter().all(VLCLibraryMediaCollectionViewGroupDescriptor::is_valid));
    }

    #[test]
    fn method_signature_matches_objc_instance_method_encoding() {
        let descriptor = VLCLibraryMediaCollectionViewGroupDescriptor::try_init_with_library_group(
            VLCMediaLibraryParentGroupType::VideoLibrary,
        )
        .expect("VideoLibrary is a supported descriptor group");

        let sig = descriptor
            .library_model_data_method_signature()
            .expect("supported descriptor must resolve a method signature");
        assert_eq!(sig.method_return_type(), "@");
        assert_eq!(sig.number_of_arguments(), 2);
        assert_eq!(sig.argument_type_at(0), Some("@"));
        assert_eq!(sig.argument_type_at(1), Some(":"));
        assert_eq!(sig.argument_type_at(2), None);

        assert!(ObjcMethodSignature::for_library_model_selector(ObjcSelector::new("")).is_none());
        assert!(
            ObjcMethodSignature::for_library_model_selector(ObjcSelector::new("unknownSelector"))
                .is_none()
        );
    }
}
