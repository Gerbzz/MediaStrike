//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoContainerView.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewVideoContainerView.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC core LGPL-2.1-or-later)
//!
//! This module provides a self-contained, safe pure-Rust port of the
//! `@protocol VLCLibraryHomeViewVideoContainerView <VLCLibraryHomeViewContainerView>`
//! interface, along with self-contained representations of its inherited superview
//! container protocol, `VLCMediaLibraryParentGroupType`,
//! `VLCLibraryMediaCollectionViewGroupDescriptor`, and
//! `VLCLibraryHomeViewMediaContainerViewDataSource`.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Default required Auto Layout constraint priority (`NSLayoutPriorityRequired = 1000.0`).
pub const LAYOUT_PRIORITY_REQUIRED: f32 = 1000.0;

/// Default collection view item reuse identifier used by home-library video containers.
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCollectionViewItemIdentifier";

/// Layout attribute corresponding to `NSLayoutAttribute` for superview pinning constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutAttribute {
    #[default]
    NotAnAttribute,
    Left,
    Right,
    Top,
    Bottom,
    Leading,
    Trailing,
    Width,
    Height,
    CenterX,
    CenterY,
}

/// Constraint relation corresponding to `NSLayoutRelation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutRelation {
    LessThanOrEqual,
    #[default]
    Equal,
    GreaterThanOrEqual,
}

/// Pure-Rust representation of an `NSLayoutConstraint` stored in
/// `VLCLibraryHomeViewContainerView.constraintsWithSuperview`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_item: String,
    pub first_attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub second_item: Option<String>,
    pub second_attribute: LayoutAttribute,
    pub multiplier: f64,
    pub constant: f64,
    pub priority: f32,
    pub active: bool,
    pub identifier: Option<String>,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            first_item: String::new(),
            first_attribute: LayoutAttribute::NotAnAttribute,
            relation: LayoutRelation::Equal,
            second_item: None,
            second_attribute: LayoutAttribute::NotAnAttribute,
            multiplier: 1.0,
            constant: 0.0,
            priority: LAYOUT_PRIORITY_REQUIRED,
            active: false,
            identifier: None,
        }
    }
}

impl LayoutConstraint {
    /// Creates an equality constraint pinning `first_item` to `second_item`.
    pub fn equal(
        first_item: impl Into<String>,
        first_attribute: LayoutAttribute,
        second_item: impl Into<String>,
        second_attribute: LayoutAttribute,
        constant: f64,
    ) -> Self {
        Self {
            first_item: first_item.into(),
            first_attribute,
            relation: LayoutRelation::Equal,
            second_item: Some(second_item.into()),
            second_attribute,
            multiplier: 1.0,
            constant,
            priority: LAYOUT_PRIORITY_REQUIRED,
            active: false,
            identifier: None,
        }
    }

    /// Validates that item names and numeric constraint parameters are well-formed.
    pub fn validate(&self) -> VlcResult<()> {
        if self.first_item.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "layout constraint requires a non-empty first_item".to_string(),
            ));
        }
        if !self.multiplier.is_finite() || !self.constant.is_finite() {
            return Err(VlcError::InvalidArg(
                "layout constraint multiplier and constant must be finite".to_string(),
            ));
        }
        if !self.priority.is_finite()
            || self.priority <= 0.0
            || self.priority > LAYOUT_PRIORITY_REQUIRED
        {
            return Err(VlcError::InvalidArg(
                "layout constraint priority must be in (0.0, 1000.0]".to_string(),
            ));
        }
        Ok(())
    }

    /// Activates or deactivates this constraint (`NSLayoutConstraint.active`).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

/// Port of `VLCMediaLibraryParentGroupType` from `VLCLibraryDataTypes.h` and
/// `enum vlc_ml_parent_type` from `vlc_media_library.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
#[repr(u32)]
pub enum VlcMediaLibraryParentGroupType {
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

impl VlcMediaLibraryParentGroupType {
    /// Converts a raw `u32` discriminant into [`VlcMediaLibraryParentGroupType`].
    pub const fn from_raw(value: u32) -> Option<Self> {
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

    /// Returns `true` if this group represents a home-library video section.
    ///
    /// Upstream groups `RecentVideos`, `VideoLibrary`, and `RecentlyAddedVideos`
    /// back the video containers on the home library view.
    pub const fn is_video_group(self) -> bool {
        matches!(
            self,
            Self::RecentVideos | Self::VideoLibrary | Self::RecentlyAddedVideos
        )
    }

    /// Returns the human-readable localized fallback title for the group.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Album => "Albums",
            Self::Artist => "Artists",
            Self::Show => "Shows",
            Self::Genre => "Genres",
            Self::Group => "Groups",
            Self::Folder => "Folders",
            Self::Playlist => "Playlists",
            Self::AudioLibrary => "Audio Library",
            Self::RecentAudios => "Recent Audio",
            Self::RecentVideos => "Recent Videos",
            Self::VideoLibrary => "Video Library",
            Self::RecentlyAddedVideos => "Recently Added Videos",
            Self::RecentlyAddedAudios => "Recently Added Audio",
            Self::FavoriteAudios => "Favorite Audio",
            Self::MostPlayedAudios => "Most Played Audio",
            Self::AllFavorites => "Favorites",
        }
    }

    /// Returns the Objective-C selector name on `VLCLibraryModel` used to fetch items.
    pub const fn library_model_data_selector(self) -> &'static str {
        match self {
            Self::Album => "listOfAlbums",
            Self::Artist => "listOfArtists",
            Self::Show => "listOfShows",
            Self::Genre => "listOfGenres",
            Self::Group => "listOfGroups",
            Self::Folder => "listOfFolders",
            Self::Playlist => "listOfPlaylists",
            Self::AudioLibrary => "listOfAudioMedia",
            Self::RecentAudios => "listOfRecentAudioMedia",
            Self::RecentVideos => "listOfRecentMedia",
            Self::VideoLibrary => "listOfVideoMedia",
            Self::RecentlyAddedVideos => "listOfRecentlyAddedMedia",
            Self::RecentlyAddedAudios => "listOfRecentlyAddedAudioMedia",
            Self::FavoriteAudios => "listOfFavoriteAudioMedia",
            Self::MostPlayedAudios => "listOfMostPlayedAudioMedia",
            Self::AllFavorites => "listOfAllFavorites",
            Self::Unknown => "",
        }
    }

    /// Returns whether this group uses a horizontal bar/carousel collection view layout.
    pub const fn is_horizontal_bar_collection_view(self) -> bool {
        matches!(
            self,
            Self::RecentVideos
                | Self::RecentAudios
                | Self::RecentlyAddedVideos
                | Self::RecentlyAddedAudios
                | Self::FavoriteAudios
                | Self::MostPlayedAudios
        )
    }
}

impl fmt::Display for VlcMediaLibraryParentGroupType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

/// Port of `VLCLibraryMediaCollectionViewGroupDescriptor` from
/// `library/VLCLibraryMediaGroupDescriptor.h`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcLibraryMediaCollectionViewGroupDescriptor {
    pub group: VlcMediaLibraryParentGroupType,
    pub library_model_data_selector: String,
    pub name: String,
    pub is_horizontal_bar_collection_view: bool,
}

impl Default for VlcLibraryMediaCollectionViewGroupDescriptor {
    fn default() -> Self {
        Self::init_with_library_group(VlcMediaLibraryParentGroupType::Unknown)
    }
}

impl VlcLibraryMediaCollectionViewGroupDescriptor {
    /// Port of `-[VLCLibraryMediaCollectionViewGroupDescriptor initWithLibraryGroup:]`.
    pub fn init_with_library_group(group: VlcMediaLibraryParentGroupType) -> Self {
        Self {
            group,
            library_model_data_selector: group.library_model_data_selector().to_string(),
            name: group.display_name().to_string(),
            is_horizontal_bar_collection_view: group.is_horizontal_bar_collection_view(),
        }
    }
}

/// Lightweight media entry tracked by [`VlcLibraryHomeViewMediaContainerViewDataSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHomeVideoMediaItem {
    pub library_id: i64,
    pub title: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl Default for VlcHomeVideoMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            title: String::new(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcHomeVideoMediaItem {
    /// Creates a media item entry with the specified library ID and title.
    pub fn new(library_id: i64, title: impl Into<String>) -> Self {
        Self {
            library_id,
            title: title.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Self-contained port of `@class VLCLibraryHomeViewMediaContainerViewDataSource`,
/// forward-declared by `VLCLibraryHomeViewVideoContainerView.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewMediaContainerViewDataSource {
    pub collection_view_item_identifier: String,
    pub group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    pub is_setup: bool,
    pub reload_count: usize,
    displayed_items: Vec<VlcHomeVideoMediaItem>,
    model_buckets: HashMap<VlcMediaLibraryParentGroupType, Vec<VlcHomeVideoMediaItem>>,
}

impl Default for VlcLibraryHomeViewMediaContainerViewDataSource {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewMediaContainerViewDataSource {
    /// Creates a new unconfigured media container data source.
    pub fn new() -> Self {
        Self {
            collection_view_item_identifier: VLC_LIBRARY_COLLECTION_VIEW_ITEM_IDENTIFIER
                .to_string(),
            group_descriptor: None,
            is_setup: false,
            reload_count: 0,
            displayed_items: Vec::new(),
            model_buckets: HashMap::new(),
        }
    }

    /// Marks the data source as configured (`- (void)setup`).
    pub fn setup(&mut self) {
        self.is_setup = true;
    }

    /// Stores backing media items for a specific parent group.
    pub fn set_items_for_group(
        &mut self,
        group: VlcMediaLibraryParentGroupType,
        items: Vec<VlcHomeVideoMediaItem>,
    ) {
        self.model_buckets.insert(group, items);
    }

    /// Assigns the group descriptor and reloads matching items when available.
    pub fn set_group_descriptor(
        &mut self,
        descriptor: VlcLibraryMediaCollectionViewGroupDescriptor,
    ) {
        let group = descriptor.group;
        self.group_descriptor = Some(descriptor);
        self.displayed_items = self.model_buckets.get(&group).cloned().unwrap_or_default();
        self.reload_count = self.reload_count.saturating_add(1);
    }

    /// Reloads the displayed items from the current `group_descriptor`.
    pub fn reload_data(&mut self) -> VlcResult<()> {
        let descriptor = self.group_descriptor.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("group_descriptor must be set before reload_data()".to_string())
        })?;
        self.displayed_items = self
            .model_buckets
            .get(&descriptor.group)
            .cloned()
            .unwrap_or_default();
        self.reload_count = self.reload_count.saturating_add(1);
        Ok(())
    }

    /// Returns the currently displayed media items.
    pub fn displayed_items(&self) -> &[VlcHomeVideoMediaItem] {
        &self.displayed_items
    }
}

/// Port of inherited `@protocol VLCLibraryHomeViewContainerView <NSObject>`.
pub trait VlcLibraryHomeViewContainerView {
    /// Returns the superview Auto Layout constraints (`constraintsWithSuperview`).
    fn constraints_with_superview(&self) -> &[LayoutConstraint];

    /// Replaces the superview Auto Layout constraints (`setConstraintsWithSuperview:`).
    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraint>);

    /// Connects the container view's bindings and activates its superview constraints (`connect`).
    fn connect(&mut self);

    /// Disconnects the container view's bindings and deactivates its superview constraints (`disconnect`).
    fn disconnect(&mut self);
}

/// Port of `@protocol VLCLibraryHomeViewVideoContainerView <VLCLibraryHomeViewContainerView>`.
///
/// Represents a home-library video container view bound to a
/// [`VlcMediaLibraryParentGroupType`], exposing its derived
/// [`VlcLibraryMediaCollectionViewGroupDescriptor`] and
/// [`VlcLibraryHomeViewMediaContainerViewDataSource`].
pub trait VlcLibraryHomeViewVideoContainerView: VlcLibraryHomeViewContainerView {
    /// `@property (readonly) VLCLibraryMediaCollectionViewGroupDescriptor *groupDescriptor;`
    fn group_descriptor(&self) -> Option<&VlcLibraryMediaCollectionViewGroupDescriptor>;

    /// `@property (readwrite, assign, nonatomic) VLCMediaLibraryParentGroupType videoGroup;`
    fn video_group(&self) -> VlcMediaLibraryParentGroupType;

    /// `@property (readonly) VLCLibraryHomeViewMediaContainerViewDataSource *dataSource;`
    fn data_source(&self) -> &VlcLibraryHomeViewMediaContainerViewDataSource;

    /// `- (void)setVideoGroup:(VLCMediaLibraryParentGroupType)group;`
    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType);
}

/// Concrete pure-Rust state holder implementing [`VlcLibraryHomeViewVideoContainerView`]
/// and [`VlcLibraryHomeViewContainerView`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewVideoContainerState {
    constraints_with_superview: Vec<LayoutConstraint>,
    connected: bool,
    video_group: VlcMediaLibraryParentGroupType,
    group_descriptor: Option<VlcLibraryMediaCollectionViewGroupDescriptor>,
    data_source: VlcLibraryHomeViewMediaContainerViewDataSource,
}

impl Default for VlcLibraryHomeViewVideoContainerState {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewVideoContainerState {
    /// Creates a new disconnected video container state with `Unknown` video group.
    pub fn new() -> Self {
        Self {
            constraints_with_superview: Vec::new(),
            connected: false,
            video_group: VlcMediaLibraryParentGroupType::Unknown,
            group_descriptor: None,
            data_source: VlcLibraryHomeViewMediaContainerViewDataSource::new(),
        }
    }

    /// Creates a new container state initialized for a specific video group.
    pub fn with_video_group(group: VlcMediaLibraryParentGroupType) -> VlcResult<Self> {
        let mut state = Self::new();
        state.try_set_video_group(group)?;
        Ok(state)
    }

    /// Returns whether the container view is currently connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Mutable accessor to configure backing data-source items or reuse identifiers.
    pub fn data_source_mut(&mut self) -> &mut VlcLibraryHomeViewMediaContainerViewDataSource {
        &mut self.data_source
    }

    /// Validates that `group` is a supported home-library video group before applying it.
    pub fn try_set_video_group(&mut self, group: VlcMediaLibraryParentGroupType) -> VlcResult<()> {
        if !group.is_video_group() {
            return Err(VlcError::InvalidArg(format!(
                "expected a video group (RecentVideos, VideoLibrary, RecentlyAddedVideos), got {group:?}"
            )));
        }
        self.set_video_group(group);
        Ok(())
    }

    /// Validates every registered superview constraint.
    pub fn validate_constraints(&self) -> VlcResult<()> {
        for constraint in &self.constraints_with_superview {
            constraint.validate()?;
        }
        Ok(())
    }
}

impl VlcLibraryHomeViewContainerView for VlcLibraryHomeViewVideoContainerState {
    fn constraints_with_superview(&self) -> &[LayoutConstraint] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, mut constraints: Vec<LayoutConstraint>) {
        for constraint in &mut constraints {
            constraint.set_active(self.connected);
        }
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        self.connected = true;
        for constraint in &mut self.constraints_with_superview {
            constraint.set_active(true);
        }
        if !self.data_source.is_setup {
            self.data_source.setup();
        }
        if self.group_descriptor.is_some() {
            let _ = self.data_source.reload_data();
        }
    }

    fn disconnect(&mut self) {
        self.connected = false;
        for constraint in &mut self.constraints_with_superview {
            constraint.set_active(false);
        }
    }
}

impl VlcLibraryHomeViewVideoContainerView for VlcLibraryHomeViewVideoContainerState {
    fn group_descriptor(&self) -> Option<&VlcLibraryMediaCollectionViewGroupDescriptor> {
        self.group_descriptor.as_ref()
    }

    fn video_group(&self) -> VlcMediaLibraryParentGroupType {
        self.video_group
    }

    fn data_source(&self) -> &VlcLibraryHomeViewMediaContainerViewDataSource {
        &self.data_source
    }

    fn set_video_group(&mut self, group: VlcMediaLibraryParentGroupType) {
        self.video_group = group;
        let descriptor = VlcLibraryMediaCollectionViewGroupDescriptor::init_with_library_group(group);
        self.data_source.set_group_descriptor(descriptor.clone());
        self.group_descriptor = Some(descriptor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_video_container_state_is_disconnected_and_unset() {
        let state = VlcLibraryHomeViewVideoContainerState::new();
        assert!(!state.is_connected());
        assert_eq!(state.video_group(), VlcMediaLibraryParentGroupType::Unknown);
        assert!(state.group_descriptor().is_none());
        assert!(state.constraints_with_superview().is_empty());
        assert!(!state.data_source().is_setup);
        assert!(state.data_source().displayed_items().is_empty());
    }

    #[test]
    fn set_video_group_updates_descriptor_and_syncs_data_source() {
        let mut state = VlcLibraryHomeViewVideoContainerState::new();

        let mut clip = VlcHomeVideoMediaItem::new(42, "Sample Clip");
        clip.duration = vlc_tick_from_sec(90);
        state
            .data_source_mut()
            .set_items_for_group(VlcMediaLibraryParentGroupType::RecentVideos, vec![clip.clone()]);

        state.set_video_group(VlcMediaLibraryParentGroupType::RecentVideos);

        assert_eq!(
            state.video_group(),
            VlcMediaLibraryParentGroupType::RecentVideos
        );
        let descriptor = state
            .group_descriptor()
            .expect("group_descriptor should be populated after set_video_group");
        assert_eq!(descriptor.group, VlcMediaLibraryParentGroupType::RecentVideos);
        assert_eq!(descriptor.library_model_data_selector, "listOfRecentMedia");
        assert!(descriptor.is_horizontal_bar_collection_view);
        assert_eq!(state.data_source().displayed_items(), &[clip]);
        assert_eq!(state.data_source().reload_count, 1);
    }

    #[test]
    fn try_set_video_group_rejects_non_video_groups() {
        let err = VlcLibraryHomeViewVideoContainerState::with_video_group(
            VlcMediaLibraryParentGroupType::AudioLibrary,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let valid = VlcLibraryHomeViewVideoContainerState::with_video_group(
            VlcMediaLibraryParentGroupType::VideoLibrary,
        )
        .expect("VideoLibrary should be accepted");
        assert_eq!(
            valid.group_descriptor().map(|d| d.is_horizontal_bar_collection_view),
            Some(false)
        );
        assert_eq!(
            VlcMediaLibraryParentGroupType::from_raw(11),
            Some(VlcMediaLibraryParentGroupType::VideoLibrary)
        );
        assert_eq!(VlcMediaLibraryParentGroupType::from_raw(999), None);
    }

    #[test]
    fn connect_and_disconnect_manage_constraints_and_data_source_setup() {
        let mut state = VlcLibraryHomeViewVideoContainerState::with_video_group(
            VlcMediaLibraryParentGroupType::RecentlyAddedVideos,
        )
        .expect("valid video group");

        let leading = LayoutConstraint::equal(
            "videoContainer",
            LayoutAttribute::Leading,
            "superview",
            LayoutAttribute::Leading,
            0.0,
        );
        state.set_constraints_with_superview(vec![leading]);
        assert!(state.validate_constraints().is_ok());
        assert!(!state.constraints_with_superview()[0].active);

        let initial_reloads = state.data_source().reload_count;
        state.connect();

        assert!(state.is_connected());
        assert!(state.data_source().is_setup);
        assert!(state.constraints_with_superview()[0].active);
        assert_eq!(state.data_source().reload_count, initial_reloads + 1);

        state.disconnect();
        assert!(!state.is_connected());
        assert!(!state.constraints_with_superview()[0].active);
    }
}
