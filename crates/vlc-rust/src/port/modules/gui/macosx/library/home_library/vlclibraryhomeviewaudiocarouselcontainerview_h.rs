//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewAudioCarouselContainerView.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcLibraryHomeViewAudioCarouselContainerView`] (along with the imported
//! [`VlcAudioLibrarySegment`] enum and [`VlcLibraryHomeViewBaseCarouselContainer`] base
//! interface) mirroring the Objective-C `@interface VLCLibraryHomeViewAudioCarouselContainerView
//! : VLCLibraryHomeViewBaseCarouselContainerView` declaration and its read-write
//! `audioLibrarySegment` property.

use std::fmt;

use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryHomeViewAudioCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_VIEW_CLASS: &str =
    "VLCLibraryHomeViewAudioCarouselContainerView";

/// Direct Objective-C superclass imported from `VLCLibraryHomeViewBaseCarouselContainerView.h`.
pub const VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_VIEW_SUPERCLASS: &str =
    "VLCLibraryHomeViewBaseCarouselContainerView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_NONNULL_ASSUMED: bool = true;

/// Notification name returned by `displayedCollectionChangedNotification` for audio carousels
/// (`VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification`).
pub const VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION: &str =
    "VLCLibraryAudioDataSourceDisplayedCollectionChangedNotification";

/// Collection view item identifier configured on the audio data source
/// (`VLCLibraryCarouselCollectionViewItemIdentifier`).
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Audio library segment selector (`VLCAudioLibrarySegment` from `VLCLibraryAudioDataSource.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(i64)]
pub enum VlcAudioLibrarySegment {
    /// Unknown or uninitialized segment (`VLCAudioLibraryUnknownSegment = -1`).
    #[default]
    Unknown = -1,
    /// Artists segment (`VLCAudioLibraryArtistsSegment = 0`).
    Artists = 0,
    /// Albums segment (`VLCAudioLibraryAlbumsSegment = 1`).
    Albums = 1,
    /// Songs segment (`VLCAudioLibrarySongsSegment = 2`).
    Songs = 2,
    /// Genres segment (`VLCAudioLibraryGenresSegment = 3`).
    Genres = 3,
    /// Recently listened to segment (`VLCAudioLibraryRecentsSegment = 4`).
    Recents = 4,
}

/// Exact-case upstream type alias for `VLCAudioLibrarySegment`.
#[allow(non_camel_case_types)]
pub type VLCAudioLibrarySegment = VlcAudioLibrarySegment;

impl VlcAudioLibrarySegment {
    /// Converts a raw `NSInteger` (`i64`) discriminant to [`VlcAudioLibrarySegment`].
    ///
    /// Returns `None` if `raw` does not match a known upstream enum case.
    pub const fn from_raw(raw: i64) -> Option<Self> {
        match raw {
            -1 => Some(Self::Unknown),
            0 => Some(Self::Artists),
            1 => Some(Self::Albums),
            2 => Some(Self::Songs),
            3 => Some(Self::Genres),
            4 => Some(Self::Recents),
            _ => None,
        }
    }

    /// Returns the raw `NSInteger` (`i64`) discriminant for this segment.
    pub const fn as_raw(self) -> i64 {
        self as i64
    }

    /// Returns the localized section header title string key used for this segment.
    pub const fn header_title(self) -> &'static str {
        match self {
            Self::Recents => "Recently listened to",
            Self::Artists => "Artists",
            Self::Albums => "Albums",
            Self::Songs => "Songs",
            Self::Genres => "Genres",
            Self::Unknown => "Unknown",
        }
    }

    /// Returns whether the header "Open Library" button should be enabled for this segment.
    pub const fn is_library_button_enabled(self) -> bool {
        !matches!(self, Self::Unknown)
    }

    /// Maps the audio library segment to the corresponding navigation sidebar segment type.
    pub const fn target_library_segment(self) -> Option<VlcAudioNavigationSegmentType> {
        match self {
            Self::Recents => Some(VlcAudioNavigationSegmentType::Music),
            Self::Artists => Some(VlcAudioNavigationSegmentType::ArtistsMusicSub),
            Self::Albums => Some(VlcAudioNavigationSegmentType::AlbumsMusicSub),
            Self::Songs => Some(VlcAudioNavigationSegmentType::SongsMusicSub),
            Self::Genres => Some(VlcAudioNavigationSegmentType::GenresMusicSub),
            Self::Unknown => None,
        }
    }
}

impl fmt::Display for VlcAudioLibrarySegment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.header_title())
    }
}

/// Target navigation sidebar segment routed by `-openLibrary:` (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcAudioNavigationSegmentType {
    /// `VLCLibraryMusicSegmentType`
    Music,
    /// `VLCLibraryArtistsMusicSubSegmentType`
    ArtistsMusicSub,
    /// `VLCLibraryAlbumsMusicSubSegmentType`
    AlbumsMusicSub,
    /// `VLCLibrarySongsMusicSubSegmentType`
    SongsMusicSub,
    /// `VLCLibraryGenresMusicSubSegmentType`
    GenresMusicSub,
}

/// Section header state corresponding to `VLCLibraryHomeViewSectionHeaderView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioCarouselSectionHeaderState {
    /// Section heading text (`headerView.title`).
    pub title: String,
    /// Whether the header's library navigation button is enabled (`headerView.libraryButton.enabled`).
    pub library_button_enabled: bool,
}

impl Default for AudioCarouselSectionHeaderState {
    fn default() -> Self {
        Self {
            title: VlcAudioLibrarySegment::Unknown.header_title().to_string(),
            library_button_enabled: false,
        }
    }
}

/// Data source state corresponding to `VLCLibraryAudioDataSource` attached to the carousel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioCarouselDataSourceState {
    /// Active audio segment (`audioLibrarySegment`).
    pub audio_library_segment: VlcAudioLibrarySegment,
    /// Item identifier (`collectionViewItemIdentifier`).
    pub collection_view_item_identifier: String,
    /// Whether `-setup` has been executed on the data source.
    pub is_setup: bool,
    /// Number of `reloadData` invocations on the data source.
    pub reload_count: u64,
}

impl Default for AudioCarouselDataSourceState {
    fn default() -> Self {
        Self {
            audio_library_segment: VlcAudioLibrarySegment::Unknown,
            collection_view_item_identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            is_setup: false,
            reload_count: 0,
        }
    }
}

/// Shared contract inherited from `VLCLibraryHomeViewBaseCarouselContainerView`.
pub trait VlcLibraryHomeViewBaseCarouselContainer {
    /// Returns the item height (`itemHeight`).
    fn item_height(&self) -> f64;

    /// Sets the item height (`setItemHeight:`).
    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()>;

    /// Returns the configured row count (`numberOfRows`).
    fn number_of_rows(&self) -> usize;

    /// Sets the configured row count (`setNumberOfRows:`).
    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()>;

    /// Returns the notification name observed for displayed collection changes.
    fn displayed_collection_changed_notification(&self) -> Option<&'static str>;

    /// Performs full container setup (`-setup`).
    fn setup(&mut self);

    /// Initializes and attaches the carousel data source (`-setupDataSource`).
    fn setup_data_source(&mut self);

    /// Configures the section header view (`-setupHeader`).
    fn setup_header(&mut self);

    /// Triggers a reload of the carousel data (`-reloadData`).
    fn reload_data(&mut self);

    /// Routes the header's "Open Library" action (`-openLibrary:`), returning the
    /// selected navigation segment if one applies.
    fn open_library(&mut self) -> Option<VlcAudioNavigationSegmentType>;
}

/// Pure-Rust representation of `VLCLibraryHomeViewAudioCarouselContainerView :
/// VLCLibraryHomeViewBaseCarouselContainerView`.
///
/// Mirrors the header declaration and exposes the `@property (readwrite) VLCAudioLibrarySegment
/// audioLibrarySegment` accessor/mutator along with inherited carousel container state.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewAudioCarouselContainerView {
    header_view: AudioCarouselSectionHeaderState,
    data_source: AudioCarouselDataSourceState,
    item_height: f64,
    number_of_rows: usize,
    collection_view_reload_count: u64,
    last_opened_segment: Option<VlcAudioNavigationSegmentType>,
    is_setup: bool,
}

/// Exact-case upstream type alias for `VLCLibraryHomeViewAudioCarouselContainerView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeViewAudioCarouselContainerView = VlcLibraryHomeViewAudioCarouselContainerView;

impl Default for VlcLibraryHomeViewAudioCarouselContainerView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewAudioCarouselContainerView {
    /// Creates a new [`VlcLibraryHomeViewAudioCarouselContainerView`] in its default
    /// `VLCAudioLibraryUnknownSegment` state.
    pub fn new() -> Self {
        Self {
            header_view: AudioCarouselSectionHeaderState::default(),
            data_source: AudioCarouselDataSourceState::default(),
            item_height: 0.0,
            number_of_rows: 1,
            collection_view_reload_count: 0,
            last_opened_segment: None,
            is_setup: false,
        }
    }

    /// Creates and initializes a container view configured for `segment`.
    pub fn with_segment(segment: VlcAudioLibrarySegment) -> Self {
        let mut view = Self::new();
        view.setup();
        view.set_audio_library_segment(segment);
        view
    }

    /// Getter for `@property (readwrite) VLCAudioLibrarySegment audioLibrarySegment`.
    pub const fn audio_library_segment(&self) -> VlcAudioLibrarySegment {
        self.data_source.audio_library_segment
    }

    /// Setter for `@property (readwrite) VLCAudioLibrarySegment audioLibrarySegment`.
    ///
    /// Mirrors `setAudioLibrarySegment:` in `VLCLibraryHomeViewAudioCarouselContainerView`:
    /// ignores redundant assignments, updates the section header title and library button
    /// enabled state, updates the underlying audio data source segment, and schedules a
    /// collection view reload.
    pub fn set_audio_library_segment(&mut self, audio_library_segment: VlcAudioLibrarySegment) {
        if audio_library_segment == self.audio_library_segment() {
            return;
        }

        self.header_view.title = audio_library_segment.header_title().to_string();
        self.header_view.library_button_enabled =
            audio_library_segment.is_library_button_enabled();
        self.data_source.audio_library_segment = audio_library_segment;
        self.collection_view_reload_count = self.collection_view_reload_count.saturating_add(1);
    }

    /// Returns a read-only view of the section header state (`headerView`).
    pub const fn header_view(&self) -> &AudioCarouselSectionHeaderState {
        &self.header_view
    }

    /// Returns a read-only view of the attached audio data source state (`dataSource`).
    pub const fn data_source(&self) -> &AudioCarouselDataSourceState {
        &self.data_source
    }

    /// Returns the number of times `collectionView.reloadData` has been triggered.
    pub const fn collection_view_reload_count(&self) -> u64 {
        self.collection_view_reload_count
    }

    /// Returns the most recent navigation segment routed by `open_library`, if any.
    pub const fn last_opened_segment(&self) -> Option<VlcAudioNavigationSegmentType> {
        self.last_opened_segment
    }

    /// Returns whether `-setup` has run on this container view.
    pub const fn is_setup(&self) -> bool {
        self.is_setup
    }
}

impl VlcLibraryHomeViewBaseCarouselContainer for VlcLibraryHomeViewAudioCarouselContainerView {
    fn item_height(&self) -> f64 {
        self.item_height
    }

    fn set_item_height(&mut self, item_height: f64) -> VlcResult<()> {
        if !item_height.is_finite() || item_height < 0.0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid carousel itemHeight: {item_height}"
            )));
        }
        self.item_height = item_height;
        Ok(())
    }

    fn number_of_rows(&self) -> usize {
        self.number_of_rows
    }

    fn set_number_of_rows(&mut self, number_of_rows: usize) -> VlcResult<()> {
        if number_of_rows == 0 {
            return Err(VlcError::InvalidArg(
                "numberOfRows must be at least 1".to_string(),
            ));
        }
        self.number_of_rows = number_of_rows;
        Ok(())
    }

    fn displayed_collection_changed_notification(&self) -> Option<&'static str> {
        Some(VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
    }

    fn setup(&mut self) {
        self.setup_data_source();
        self.setup_header();
        self.is_setup = true;
    }

    fn setup_data_source(&mut self) {
        self.data_source.collection_view_item_identifier =
            VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string();
        self.data_source.is_setup = true;
    }

    fn setup_header(&mut self) {
        let segment = self.audio_library_segment();
        self.header_view.title = segment.header_title().to_string();
        self.header_view.library_button_enabled = segment.is_library_button_enabled();
    }

    fn reload_data(&mut self) {
        self.data_source.reload_count = self.data_source.reload_count.saturating_add(1);
        self.collection_view_reload_count = self.collection_view_reload_count.saturating_add(1);
    }

    fn open_library(&mut self) -> Option<VlcAudioNavigationSegmentType> {
        let target = self.audio_library_segment().target_library_segment();
        if let Some(segment) = target {
            self.last_opened_segment = Some(segment);
        }
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_constants_and_segment_discriminants_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_VIEW_CLASS,
            "VLCLibraryHomeViewAudioCarouselContainerView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_VIEW_SUPERCLASS,
            "VLCLibraryHomeViewBaseCarouselContainerView"
        );
        assert!(VLC_LIBRARY_HOME_VIEW_AUDIO_CAROUSEL_CONTAINER_NONNULL_ASSUMED);

        assert_eq!(VlcAudioLibrarySegment::Unknown.as_raw(), -1);
        assert_eq!(VlcAudioLibrarySegment::Artists.as_raw(), 0);
        assert_eq!(VlcAudioLibrarySegment::Albums.as_raw(), 1);
        assert_eq!(VlcAudioLibrarySegment::Songs.as_raw(), 2);
        assert_eq!(VlcAudioLibrarySegment::Genres.as_raw(), 3);
        assert_eq!(VlcAudioLibrarySegment::Recents.as_raw(), 4);
        assert_eq!(
            VlcAudioLibrarySegment::from_raw(4),
            Some(VlcAudioLibrarySegment::Recents)
        );
        assert_eq!(VlcAudioLibrarySegment::from_raw(99), None);
    }

    #[test]
    fn setting_audio_library_segment_updates_header_and_triggers_reload() {
        let mut container = VLCLibraryHomeViewAudioCarouselContainerView::new();
        container.setup();
        assert!(container.is_setup());
        assert!(container.data_source().is_setup);
        assert_eq!(
            container.audio_library_segment(),
            VLCAudioLibrarySegment::Unknown
        );
        assert!(!container.header_view().library_button_enabled);
        assert_eq!(container.header_view().title, "Unknown");
        assert_eq!(container.collection_view_reload_count(), 0);

        container.set_audio_library_segment(VLCAudioLibrarySegment::Recents);
        assert_eq!(
            container.audio_library_segment(),
            VLCAudioLibrarySegment::Recents
        );
        assert_eq!(container.header_view().title, "Recently listened to");
        assert!(container.header_view().library_button_enabled);
        assert_eq!(container.collection_view_reload_count(), 1);

        // Redundant assignment is a no-op.
        container.set_audio_library_segment(VLCAudioLibrarySegment::Recents);
        assert_eq!(container.collection_view_reload_count(), 1);

        // Switching back to Unknown disables the library button again.
        container.set_audio_library_segment(VLCAudioLibrarySegment::Unknown);
        assert!(!container.header_view().library_button_enabled);
        assert_eq!(container.header_view().title, "Unknown");
        assert_eq!(container.collection_view_reload_count(), 2);
    }

    #[test]
    fn open_library_and_base_properties_validate_inputs() {
        let mut container =
            VlcLibraryHomeViewAudioCarouselContainerView::with_segment(VlcAudioLibrarySegment::Albums);
        assert_eq!(
            container.displayed_collection_changed_notification(),
            Some(VLC_LIBRARY_AUDIO_DATA_SOURCE_DISPLAYED_COLLECTION_CHANGED_NOTIFICATION)
        );
        assert_eq!(
            container.open_library(),
            Some(VlcAudioNavigationSegmentType::AlbumsMusicSub)
        );
        assert_eq!(
            container.last_opened_segment(),
            Some(VlcAudioNavigationSegmentType::AlbumsMusicSub)
        );

        assert!(container.set_item_height(210.5).is_ok());
        assert_eq!(container.item_height(), 210.5);
        assert!(matches!(
            container.set_item_height(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            container.set_item_height(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(container.set_number_of_rows(2).is_ok());
        assert_eq!(container.number_of_rows(), 2);
        assert!(matches!(
            container.set_number_of_rows(0),
            Err(VlcError::InvalidArg(_))
        ));

        container.reload_data();
        assert_eq!(container.data_source().reload_count, 1);
        assert_eq!(container.collection_view_reload_count(), 2);
    }
}
