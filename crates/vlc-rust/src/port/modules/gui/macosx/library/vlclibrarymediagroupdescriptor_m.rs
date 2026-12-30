//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryMediaGroupDescriptor.m`
//! (and its interface declaration in `VLCLibraryMediaGroupDescriptor.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Parent group categories for macOS media library collection views
/// (`VLCMediaLibraryParentGroupType` in `VLCLibraryDataTypes.h` / `vlc_ml_parent_type`).
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub enum VLCMediaLibraryParentGroupType {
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

impl VLCMediaLibraryParentGroupType {
    /// Converts a raw discriminant value into a `VLCMediaLibraryParentGroupType`.
    pub const fn from_raw(value: usize) -> Option<Self> {
        match value {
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
}

impl TryFrom<usize> for VLCMediaLibraryParentGroupType {
    type Error = VlcError;

    fn try_from(value: usize) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("unknown VLCMediaLibraryParentGroupType value: {value}"))
        })
    }
}

/// Objective-C selector references on `VLCLibraryModel` used by collection view group descriptors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibraryModelDataSelector {
    /// `@selector(listOfRecentlyAddedVideoMedia)`
    ListOfRecentlyAddedVideoMedia,
    /// `@selector(listOfRecentlyAddedAudioMedia)`
    ListOfRecentlyAddedAudioMedia,
    /// `@selector(listOfRecentMedia)`
    ListOfRecentMedia,
    /// `@selector(listOfVideoMedia)`
    ListOfVideoMedia,
}

impl VLCLibraryModelDataSelector {
    /// Returns the canonical Objective-C selector string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ListOfRecentlyAddedVideoMedia => "listOfRecentlyAddedVideoMedia",
            Self::ListOfRecentlyAddedAudioMedia => "listOfRecentlyAddedAudioMedia",
            Self::ListOfRecentMedia => "listOfRecentMedia",
            Self::ListOfVideoMedia => "listOfVideoMedia",
        }
    }
}

impl fmt::Display for VLCLibraryModelDataSelector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pure-Rust representation of `NSMethodSignature` returned by
/// `[VLCLibraryModel instanceMethodSignatureForSelector:_libraryModelDataSelector]`.
///
/// Each supported selector is a zero-argument getter returning an `NSArray *`
/// (`VLCMediaLibraryMediaItem *` elements), so its Objective-C runtime encoding
/// is `"@@:"` (object return `@`, implicit `self` `@`, implicit `_cmd` `:`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCMethodSignature {
    objc_types: &'static str,
    number_of_arguments: usize,
    method_return_type: &'static str,
    is_oneway: bool,
}

impl VLCMethodSignature {
    /// Resolves the `VLCLibraryModel` instance method signature for a known data selector.
    pub const fn for_library_model_selector(_selector: VLCLibraryModelDataSelector) -> Self {
        Self {
            objc_types: "@@:",
            number_of_arguments: 2,
            method_return_type: "@",
            is_oneway: false,
        }
    }

    /// Objective-C runtime type encoding string.
    pub const fn objc_types(&self) -> &'static str {
        self.objc_types
    }

    /// Total argument count including implicit `self` and `_cmd`.
    pub const fn number_of_arguments(&self) -> usize {
        self.number_of_arguments
    }

    /// Objective-C return type encoding.
    pub const fn method_return_type(&self) -> &'static str {
        self.method_return_type
    }

    /// Whether the method is marked `oneway`.
    pub const fn is_oneway(&self) -> bool {
        self.is_oneway
    }
}

/// Pure-Rust port of `VLCLibraryMediaCollectionViewGroupDescriptor`.
///
/// Describes a media library collection view section, binding a
/// [`VLCMediaLibraryParentGroupType`] to its `VLCLibraryModel` data selector,
/// method signature, display name, and layout orientation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMediaCollectionViewGroupDescriptor {
    group: VLCMediaLibraryParentGroupType,
    library_model_data_selector: Option<VLCLibraryModelDataSelector>,
    library_model_data_method_signature: Option<VLCMethodSignature>,
    name: String,
    is_horizontal_bar_collection_view: bool,
}

impl VLCLibraryMediaCollectionViewGroupDescriptor {
    /// Constructs a group descriptor matching `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    ///
    /// Unsupported group variants fall back to [`VLCMediaLibraryParentGroupType::Unknown`]
    /// with `None` selector/method signature, matching upstream behavior where
    /// `NSAssert(1, ...)` evaluates truthy and sets `_group = VLCMediaLibraryParentGroupTypeUnknown`.
    pub fn init_with_library_group(group: VLCMediaLibraryParentGroupType) -> Self {
        match Self::try_init_with_library_group(group) {
            Ok(descriptor) => descriptor,
            Err(_) => Self {
                group: VLCMediaLibraryParentGroupType::Unknown,
                library_model_data_selector: None,
                library_model_data_method_signature: None,
                name: String::new(),
                is_horizontal_bar_collection_view: false,
            },
        }
    }

    /// Fallible constructor returning [`VlcError::InvalidArg`] for unsupported group values.
    pub fn try_init_with_library_group(group: VLCMediaLibraryParentGroupType) -> VlcResult<Self> {
        let (selector, is_horizontal, name) = match group {
            VLCMediaLibraryParentGroupType::RecentlyAddedVideos => (
                VLCLibraryModelDataSelector::ListOfRecentlyAddedVideoMedia,
                true,
                "Recently added videos",
            ),
            VLCMediaLibraryParentGroupType::RecentlyAddedAudios => (
                VLCLibraryModelDataSelector::ListOfRecentlyAddedAudioMedia,
                true,
                "Recently added music",
            ),
            VLCMediaLibraryParentGroupType::RecentVideos => (
                VLCLibraryModelDataSelector::ListOfRecentMedia,
                true,
                "Recents",
            ),
            VLCMediaLibraryParentGroupType::VideoLibrary => (
                VLCLibraryModelDataSelector::ListOfVideoMedia,
                false,
                "Library",
            ),
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "Cannot construct group descriptor from invalid VLCMediaLibraryParentGroupType value: {other:?}"
                )));
            }
        };

        let signature = VLCMethodSignature::for_library_model_selector(selector);

        Ok(Self {
            group,
            library_model_data_selector: Some(selector),
            library_model_data_method_signature: Some(signature),
            name: name.to_owned(),
            is_horizontal_bar_collection_view: is_horizontal,
        })
    }

    /// Returns the resolved library parent group type.
    pub const fn group(&self) -> VLCMediaLibraryParentGroupType {
        self.group
    }

    /// Returns the `VLCLibraryModel` data selector, or `None` when [`Self::group`] is `Unknown`.
    pub const fn library_model_data_selector(&self) -> Option<VLCLibraryModelDataSelector> {
        self.library_model_data_selector
    }

    /// Returns the Objective-C selector name string, if present.
    pub const fn library_model_data_selector_name(&self) -> Option<&'static str> {
        match self.library_model_data_selector {
            Some(sel) => Some(sel.as_str()),
            None => None,
        }
    }

    /// Returns the resolved `VLCLibraryModel` method signature, or `None` for invalid groups.
    pub fn library_model_data_method_signature(&self) -> Option<&VLCMethodSignature> {
        self.library_model_data_method_signature.as_ref()
    }

    /// Returns the localized display name for this group section.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns `true` when this group is displayed as a horizontal bar collection view.
    pub const fn is_horizontal_bar_collection_view(&self) -> bool {
        self.is_horizontal_bar_collection_view
    }

    /// Returns `true` when the descriptor resolved to a supported non-`Unknown` group.
    pub const fn is_valid(&self) -> bool {
        !matches!(self.group, VLCMediaLibraryParentGroupType::Unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_groups_map_selectors_names_and_layout() {
        let cases = [
            (
                VLCMediaLibraryParentGroupType::RecentlyAddedVideos,
                VLCLibraryModelDataSelector::ListOfRecentlyAddedVideoMedia,
                "listOfRecentlyAddedVideoMedia",
                true,
                "Recently added videos",
            ),
            (
                VLCMediaLibraryParentGroupType::RecentlyAddedAudios,
                VLCLibraryModelDataSelector::ListOfRecentlyAddedAudioMedia,
                "listOfRecentlyAddedAudioMedia",
                true,
                "Recently added music",
            ),
            (
                VLCMediaLibraryParentGroupType::RecentVideos,
                VLCLibraryModelDataSelector::ListOfRecentMedia,
                "listOfRecentMedia",
                true,
                "Recents",
            ),
            (
                VLCMediaLibraryParentGroupType::VideoLibrary,
                VLCLibraryModelDataSelector::ListOfVideoMedia,
                "listOfVideoMedia",
                false,
                "Library",
            ),
        ];

        for (group, expected_sel, expected_sel_name, expected_horizontal, expected_name) in cases {
            let desc = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(group);
            assert!(desc.is_valid());
            assert_eq!(desc.group(), group);
            assert_eq!(desc.library_model_data_selector(), Some(expected_sel));
            assert_eq!(desc.library_model_data_selector_name(), Some(expected_sel_name));
            assert_eq!(desc.is_horizontal_bar_collection_view(), expected_horizontal);
            assert_eq!(desc.name(), expected_name);

            let sig = desc
                .library_model_data_method_signature()
                .expect("supported group should resolve a method signature");
            assert_eq!(sig.objc_types(), "@@:");
            assert_eq!(sig.number_of_arguments(), 2);
            assert_eq!(sig.method_return_type(), "@");
            assert!(!sig.is_oneway());
        }
    }

    #[test]
    fn unsupported_group_falls_back_to_unknown_in_init_and_errors_in_try_init() {
        let unsupported = [
            VLCMediaLibraryParentGroupType::Unknown,
            VLCMediaLibraryParentGroupType::Album,
            VLCMediaLibraryParentGroupType::AudioLibrary,
            VLCMediaLibraryParentGroupType::AllFavorites,
        ];

        for group in unsupported {
            let desc = VLCLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(group);
            assert!(!desc.is_valid());
            assert_eq!(desc.group(), VLCMediaLibraryParentGroupType::Unknown);
            assert_eq!(desc.library_model_data_selector(), None);
            assert_eq!(desc.library_model_data_selector_name(), None);
            assert_eq!(desc.library_model_data_method_signature(), None);
            assert_eq!(desc.name(), "");
            assert!(!desc.is_horizontal_bar_collection_view());

            let err = VLCLibraryMediaCollectionViewGroupDescriptor::try_init_with_library_group(group)
                .expect_err("unsupported group must fail try_init");
            assert!(matches!(err, VlcError::InvalidArg(_)));
        }
    }

    #[test]
    fn parent_group_type_raw_roundtrip() {
        assert_eq!(
            VLCMediaLibraryParentGroupType::from_raw(0),
            Some(VLCMediaLibraryParentGroupType::Unknown)
        );
        assert_eq!(
            VLCMediaLibraryParentGroupType::from_raw(12),
            Some(VLCMediaLibraryParentGroupType::RecentlyAddedVideos)
        );
        assert_eq!(
            VLCMediaLibraryParentGroupType::from_raw(16),
            Some(VLCMediaLibraryParentGroupType::AllFavorites)
        );
        assert_eq!(VLCMediaLibraryParentGroupType::from_raw(17), None);
        assert!(VLCMediaLibraryParentGroupType::try_from(99).is_err());
    }
}
