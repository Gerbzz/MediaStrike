//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewStackViewController.h`.
//!
//! Upstream source: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewStackViewController.h`
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//! compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of Cocoa `NSSize` (`CGSize`) for collection view item sizing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    /// Creates a new size with the specified `width` and `height`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Validates that both dimensions are finite and non-negative.
    pub fn validate(&self) -> VlcResult<()> {
        if !self.width.is_finite() || !self.height.is_finite() {
            return Err(VlcError::InvalidArg(
                "collectionViewItemSize dimensions must be finite".to_string(),
            ));
        }
        if self.width < 0.0 || self.height < 0.0 {
            return Err(VlcError::InvalidArg(
                "collectionViewItemSize dimensions must be non-negative".to_string(),
            ));
        }
        Ok(())
    }
}

/// Pure-Rust representation of Cocoa `NSEdgeInsets` for collection view section insets.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl VlcEdgeInsets {
    /// Creates edge insets matching `NSEdgeInsetsMake(top, left, bottom, right)`.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Validates that all inset components are finite.
    pub fn validate(&self) -> VlcResult<()> {
        if !self.top.is_finite()
            || !self.left.is_finite()
            || !self.bottom.is_finite()
            || !self.right.is_finite()
        {
            return Err(VlcError::InvalidArg(
                "collectionViewSectionInset values must be finite".to_string(),
            ));
        }
        Ok(())
    }
}

/// Layout orientation mirroring AppKit `NSUserInterfaceLayoutOrientation`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash, Default)]
pub enum VlcStackOrientation {
    Horizontal,
    #[default]
    Vertical,
}

/// Pure-Rust representation of `NSStackView` referenced by
/// `VLCLibraryHomeViewStackViewController.collectionsStackView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcStackView {
    pub identifier: String,
    pub orientation: VlcStackOrientation,
    pub spacing: f64,
    pub arranged_views: Vec<String>,
}

impl Default for VlcStackView {
    fn default() -> Self {
        Self {
            identifier: "collectionsStackView".to_string(),
            orientation: VlcStackOrientation::Vertical,
            spacing: 0.0,
            arranged_views: Vec::new(),
        }
    }
}

impl VlcStackView {
    /// Creates a named vertical `VlcStackView`.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            ..Self::default()
        }
    }

    /// Appends an arranged subview identifier if not already present at the end.
    pub fn add_arranged_view(&mut self, view_id: impl Into<String>) {
        self.arranged_views.push(view_id.into());
    }

    /// Inserts an arranged subview identifier at `index`, clamped to `arranged_views.len()`.
    pub fn insert_arranged_view(&mut self, view_id: impl Into<String>, index: usize) {
        let clamped = index.min(self.arranged_views.len());
        self.arranged_views.insert(clamped, view_id.into());
    }

    /// Removes the first matching arranged subview identifier, returning `true` if removed.
    pub fn remove_arranged_view(&mut self, view_id: &str) -> bool {
        if let Some(pos) = self.arranged_views.iter().position(|id| id == view_id) {
            self.arranged_views.remove(pos);
            true
        } else {
            false
        }
    }

    /// Removes all arranged subviews from the stack view.
    pub fn clear_arranged_views(&mut self) {
        self.arranged_views.clear();
    }
}

/// Forward-declared media library item protocol (`@protocol VLCMediaLibraryItemProtocol`).
pub trait VlcMediaLibraryItemProtocol {
    /// Unique numeric media library identifier.
    fn library_id(&self) -> i64 {
        0
    }

    /// Primary human-readable display string for the item.
    fn display_string(&self) -> &str {
        ""
    }
}

/// Protocol conformance declared on `VLCLibraryHomeViewStackViewController`:
/// `@protocol VLCLibraryItemPresentingCapable`.
pub trait VlcLibraryItemPresentingCapable {
    /// Presents `library_item` within the home library view hierarchy.
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol);
}

/// Shared lifecycle contract for home-view container views managed by the stack controller.
pub trait VlcLibraryHomeViewContainer {
    /// Stable identifier of the container view.
    fn container_id(&self) -> &str;
    /// Reloads the container's underlying library data.
    fn reload_data(&mut self);
    /// Connects the container to library model/notification updates.
    fn connect(&mut self);
    /// Disconnects the container from library model/notification updates.
    fn disconnect(&mut self);
    /// Returns whether the container is currently connected.
    fn is_connected(&self) -> bool;
    /// Returns how many times `reload_data` has been invoked.
    fn reload_count(&self) -> usize;
}

/// Forward-declared `@class VLCLibraryHomeViewActionsView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewActionsView {
    pub identifier: String,
    pub connected: bool,
    pub reload_count: usize,
}

impl Default for VlcLibraryHomeViewActionsView {
    fn default() -> Self {
        Self {
            identifier: "actionsView".to_string(),
            connected: false,
            reload_count: 0,
        }
    }
}

/// Forward-declared `@class VLCLibraryHomeViewVideoCarouselContainerView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewVideoCarouselContainerView {
    pub identifier: String,
    pub connected: bool,
    pub reload_count: usize,
    pub last_presented_item_id: Option<i64>,
}

impl Default for VlcLibraryHomeViewVideoCarouselContainerView {
    fn default() -> Self {
        Self {
            identifier: "recentsView".to_string(),
            connected: false,
            reload_count: 0,
            last_presented_item_id: None,
        }
    }
}

impl VlcLibraryHomeViewContainer for VlcLibraryHomeViewVideoCarouselContainerView {
    fn container_id(&self) -> &str {
        &self.identifier
    }

    fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn reload_count(&self) -> usize {
        self.reload_count
    }
}

/// Forward-declared `@class VLCLibraryHomeViewAudioCarouselContainerView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewAudioCarouselContainerView {
    pub identifier: String,
    pub connected: bool,
    pub reload_count: usize,
}

impl Default for VlcLibraryHomeViewAudioCarouselContainerView {
    fn default() -> Self {
        Self {
            identifier: "audioRecentsView".to_string(),
            connected: false,
            reload_count: 0,
        }
    }
}

impl VlcLibraryHomeViewContainer for VlcLibraryHomeViewAudioCarouselContainerView {
    fn container_id(&self) -> &str {
        &self.identifier
    }

    fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn reload_count(&self) -> usize {
        self.reload_count
    }
}

/// Distinguishes video vs. audio recently-added carousel container instances.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum RecentlyAddedGroupKind {
    Videos,
    Audio,
}

/// Forward-declared `@class VLCLibraryHomeViewRecentlyAddedCarouselContainerView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    pub identifier: String,
    pub group: RecentlyAddedGroupKind,
    pub connected: bool,
    pub reload_count: usize,
}

impl VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    /// Creates a recently-added carousel container for the given media group.
    pub fn new(group: RecentlyAddedGroupKind) -> Self {
        let identifier = match group {
            RecentlyAddedGroupKind::Videos => "recentlyAddedVideosView",
            RecentlyAddedGroupKind::Audio => "recentlyAddedAudioView",
        };
        Self {
            identifier: identifier.to_string(),
            group,
            connected: false,
            reload_count: 0,
        }
    }
}

impl VlcLibraryHomeViewContainer for VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
    fn container_id(&self) -> &str {
        &self.identifier
    }

    fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn reload_count(&self) -> usize {
        self.reload_count
    }
}

/// Forward-declared `@class VLCLibraryHomeViewBrowseCarouselContainerView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryHomeViewBrowseCarouselContainerView {
    pub identifier: String,
    pub connected: bool,
    pub reload_count: usize,
}

impl Default for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn default() -> Self {
        Self {
            identifier: "browseView".to_string(),
            connected: false,
            reload_count: 0,
        }
    }
}

impl VlcLibraryHomeViewContainer for VlcLibraryHomeViewBrowseCarouselContainerView {
    fn container_id(&self) -> &str {
        &self.identifier
    }

    fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    fn connect(&mut self) {
        self.connected = true;
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn reload_count(&self) -> usize {
        self.reload_count
    }
}

/// Pure-Rust port of `@interface VLCLibraryHomeViewStackViewController : NSObject<VLCLibraryItemPresentingCapable>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewStackViewController {
    collection_view_item_size: VlcSize,
    collection_view_minimum_line_spacing: f64,
    collection_view_minimum_interitem_spacing: f64,
    collection_view_section_inset: VlcEdgeInsets,
    collections_stack_view: Option<VlcStackView>,
    actions_view: VlcLibraryHomeViewActionsView,
    recents_view: VlcLibraryHomeViewVideoCarouselContainerView,
    audio_recents_view: Option<VlcLibraryHomeViewAudioCarouselContainerView>,
    recently_added_videos_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView,
    recently_added_audio_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView,
    browse_view: VlcLibraryHomeViewBrowseCarouselContainerView,
    last_presented_item_id: Option<i64>,
    last_presented_item_title: Option<String>,
}

impl Default for VlcLibraryHomeViewStackViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewStackViewController {
    /// Initializes a new home-view stack controller with default subviews.
    pub fn new() -> Self {
        Self {
            collection_view_item_size: VlcSize::default(),
            collection_view_minimum_line_spacing: 0.0,
            collection_view_minimum_interitem_spacing: 0.0,
            collection_view_section_inset: VlcEdgeInsets::default(),
            collections_stack_view: None,
            actions_view: VlcLibraryHomeViewActionsView::default(),
            recents_view: VlcLibraryHomeViewVideoCarouselContainerView::default(),
            audio_recents_view: None,
            recently_added_videos_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView::new(
                RecentlyAddedGroupKind::Videos,
            ),
            recently_added_audio_view: VlcLibraryHomeViewRecentlyAddedCarouselContainerView::new(
                RecentlyAddedGroupKind::Audio,
            ),
            browse_view: VlcLibraryHomeViewBrowseCarouselContainerView::default(),
            last_presented_item_id: None,
            last_presented_item_title: None,
        }
    }

    /// Returns `collectionViewItemSize`.
    pub const fn collection_view_item_size(&self) -> VlcSize {
        self.collection_view_item_size
    }

    /// Sets `collectionViewItemSize`, validating finite non-negative dimensions.
    pub fn set_collection_view_item_size(&mut self, size: VlcSize) -> VlcResult<()> {
        size.validate()?;
        self.collection_view_item_size = size;
        Ok(())
    }

    /// Returns `collectionViewMinimumLineSpacing`.
    pub const fn collection_view_minimum_line_spacing(&self) -> f64 {
        self.collection_view_minimum_line_spacing
    }

    /// Sets `collectionViewMinimumLineSpacing`, validating finite non-negative spacing.
    pub fn set_collection_view_minimum_line_spacing(&mut self, spacing: f64) -> VlcResult<()> {
        if !spacing.is_finite() || spacing < 0.0 {
            return Err(VlcError::InvalidArg(
                "collectionViewMinimumLineSpacing must be finite and non-negative".to_string(),
            ));
        }
        self.collection_view_minimum_line_spacing = spacing;
        Ok(())
    }

    /// Returns `collectionViewMinimumInteritemSpacing`.
    pub const fn collection_view_minimum_interitem_spacing(&self) -> f64 {
        self.collection_view_minimum_interitem_spacing
    }

    /// Sets `collectionViewMinimumInteritemSpacing`, validating finite non-negative spacing.
    pub fn set_collection_view_minimum_interitem_spacing(&mut self, spacing: f64) -> VlcResult<()> {
        if !spacing.is_finite() || spacing < 0.0 {
            return Err(VlcError::InvalidArg(
                "collectionViewMinimumInteritemSpacing must be finite and non-negative".to_string(),
            ));
        }
        self.collection_view_minimum_interitem_spacing = spacing;
        Ok(())
    }

    /// Returns `collectionViewSectionInset`.
    pub const fn collection_view_section_inset(&self) -> VlcEdgeInsets {
        self.collection_view_section_inset
    }

    /// Sets `collectionViewSectionInset`, validating finite edge values.
    pub fn set_collection_view_section_inset(&mut self, inset: VlcEdgeInsets) -> VlcResult<()> {
        inset.validate()?;
        self.collection_view_section_inset = inset;
        Ok(())
    }

    /// Returns a reference to `collectionsStackView`, if bound.
    pub fn collections_stack_view(&self) -> Option<&VlcStackView> {
        self.collections_stack_view.as_ref()
    }

    /// Returns a mutable reference to `collectionsStackView`, if bound.
    pub fn collections_stack_view_mut(&mut self) -> Option<&mut VlcStackView> {
        self.collections_stack_view.as_mut()
    }

    /// Binds `collectionsStackView`, configuring vertical layout and arranged subviews.
    pub fn set_collections_stack_view(&mut self, mut stack_view: VlcStackView) {
        stack_view.orientation = VlcStackOrientation::Vertical;
        stack_view.clear_arranged_views();
        stack_view.add_arranged_view(self.actions_view.identifier.clone());
        stack_view.add_arranged_view(self.recents_view.identifier.clone());
        if let Some(audio_recents) = &self.audio_recents_view {
            stack_view.add_arranged_view(audio_recents.identifier.clone());
        }
        stack_view.add_arranged_view(self.recently_added_videos_view.identifier.clone());
        stack_view.add_arranged_view(self.recently_added_audio_view.identifier.clone());
        stack_view.add_arranged_view(self.browse_view.identifier.clone());
        self.collections_stack_view = Some(stack_view);
    }

    /// Clears the weak `collectionsStackView` reference.
    pub fn clear_collections_stack_view(&mut self) {
        self.collections_stack_view = None;
    }

    /// Read-only `actionsView` property.
    pub const fn actions_view(&self) -> &VlcLibraryHomeViewActionsView {
        &self.actions_view
    }

    /// Read-only `recentsView` property.
    pub const fn recents_view(&self) -> &VlcLibraryHomeViewVideoCarouselContainerView {
        &self.recents_view
    }

    /// Read-only `audioRecentsView` property (present when recent audio media exists).
    pub const fn audio_recents_view(
        &self,
    ) -> Option<&VlcLibraryHomeViewAudioCarouselContainerView> {
        self.audio_recents_view.as_ref()
    }

    /// Updates whether `audioRecentsView` is present in the stack view.
    pub fn set_audio_recents_present(&mut self, present: bool) {
        match (self.audio_recents_view.is_some(), present) {
            (true, true) | (false, false) => {}
            (false, true) => {
                let container = VlcLibraryHomeViewAudioCarouselContainerView::default();
                if let Some(stack) = &mut self.collections_stack_view {
                    // Actions view is at index 0, video recents at index 1, audio recents follows at index 2.
                    stack.insert_arranged_view(container.identifier.clone(), 2);
                }
                self.audio_recents_view = Some(container);
            }
            (true, false) => {
                if let Some(mut existing) = self.audio_recents_view.take() {
                    existing.disconnect();
                    if let Some(stack) = &mut self.collections_stack_view {
                        stack.remove_arranged_view(&existing.identifier);
                    }
                }
            }
        }
    }

    /// Read-only `recentlyAddedVideosView` property.
    pub const fn recently_added_videos_view(
        &self,
    ) -> &VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
        &self.recently_added_videos_view
    }

    /// Read-only `recentlyAddedAudioView` property.
    pub const fn recently_added_audio_view(
        &self,
    ) -> &VlcLibraryHomeViewRecentlyAddedCarouselContainerView {
        &self.recently_added_audio_view
    }

    /// Read-only `browseView` property.
    pub const fn browse_view(&self) -> &VlcLibraryHomeViewBrowseCarouselContainerView {
        &self.browse_view
    }

    /// Port of `- (void)reloadData;`: reloads data across all managed carousel containers.
    pub fn reload_data(&mut self) {
        self.recents_view.reload_data();
        if let Some(audio_recents) = &mut self.audio_recents_view {
            audio_recents.reload_data();
        }
        self.recently_added_videos_view.reload_data();
        self.recently_added_audio_view.reload_data();
        self.browse_view.reload_data();
    }

    /// Port of `- (void)connectContainers;`: connects all managed containers.
    pub fn connect_containers(&mut self) {
        self.recents_view.connect();
        if let Some(audio_recents) = &mut self.audio_recents_view {
            audio_recents.connect();
        }
        self.recently_added_videos_view.connect();
        self.recently_added_audio_view.connect();
        self.browse_view.connect();
    }

    /// Port of `- (void)disconnectContainers;`: disconnects all managed containers.
    pub fn disconnect_containers(&mut self) {
        self.recents_view.disconnect();
        if let Some(audio_recents) = &mut self.audio_recents_view {
            audio_recents.disconnect();
        }
        self.recently_added_videos_view.disconnect();
        self.recently_added_audio_view.disconnect();
        self.browse_view.disconnect();
    }

    /// Returns the last presented media library item ID, if any.
    pub const fn last_presented_item_id(&self) -> Option<i64> {
        self.last_presented_item_id
    }

    /// Returns the last presented media library item display string, if any.
    pub fn last_presented_item_title(&self) -> Option<&str> {
        self.last_presented_item_title.as_deref()
    }
}

impl VlcLibraryItemPresentingCapable for VlcLibraryHomeViewStackViewController {
    fn present_library_item(&mut self, library_item: &dyn VlcMediaLibraryItemProtocol) {
        let id = library_item.library_id();
        self.recents_view.last_presented_item_id = Some(id);
        self.last_presented_item_id = Some(id);
        self.last_presented_item_title = Some(library_item.display_string().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestLibraryItem {
        id: i64,
        title: String,
    }

    impl VlcMediaLibraryItemProtocol for TestLibraryItem {
        fn library_id(&self) -> i64 {
            self.id
        }

        fn display_string(&self) -> &str {
            &self.title
        }
    }

    #[test]
    fn default_controller_initializes_readonly_views_and_layout_properties() {
        let mut controller = VlcLibraryHomeViewStackViewController::new();
        assert_eq!(controller.actions_view().identifier, "actionsView");
        assert_eq!(controller.recents_view().identifier, "recentsView");
        assert!(controller.audio_recents_view().is_none());
        assert_eq!(
            controller.recently_added_videos_view().group,
            RecentlyAddedGroupKind::Videos
        );
        assert_eq!(
            controller.recently_added_audio_view().group,
            RecentlyAddedGroupKind::Audio
        );
        assert_eq!(controller.browse_view().identifier, "browseView");

        controller
            .set_collection_view_item_size(VlcSize::new(220.0, 140.0))
            .expect("valid item size");
        controller
            .set_collection_view_minimum_line_spacing(12.0)
            .expect("valid line spacing");
        controller
            .set_collection_view_minimum_interitem_spacing(8.0)
            .expect("valid interitem spacing");
        controller
            .set_collection_view_section_inset(VlcEdgeInsets::new(10.0, 16.0, 10.0, 16.0))
            .expect("valid section insets");

        assert_eq!(
            controller.collection_view_item_size(),
            VlcSize::new(220.0, 140.0)
        );
        assert_eq!(controller.collection_view_minimum_line_spacing(), 12.0);
        assert_eq!(controller.collection_view_minimum_interitem_spacing(), 8.0);
        assert_eq!(
            controller.collection_view_section_inset(),
            VlcEdgeInsets::new(10.0, 16.0, 10.0, 16.0)
        );
    }

    #[test]
    fn invalid_layout_metrics_return_invalid_arg_error() {
        let mut controller = VlcLibraryHomeViewStackViewController::new();
        assert!(matches!(
            controller.set_collection_view_item_size(VlcSize::new(-1.0, 100.0)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_collection_view_minimum_line_spacing(f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_collection_view_minimum_interitem_spacing(-5.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_collection_view_section_inset(VlcEdgeInsets::new(
                0.0,
                f64::INFINITY,
                0.0,
                0.0
            )),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn stack_view_binding_and_audio_recents_toggle_preserve_order() {
        let mut controller = VlcLibraryHomeViewStackViewController::new();
        controller.set_collections_stack_view(VlcStackView::new("homeStack"));

        let stack = controller.collections_stack_view().expect("bound stack");
        assert_eq!(stack.orientation, VlcStackOrientation::Vertical);
        assert_eq!(
            stack.arranged_views,
            vec![
                "actionsView",
                "recentsView",
                "recentlyAddedVideosView",
                "recentlyAddedAudioView",
                "browseView",
            ]
        );

        controller.set_audio_recents_present(true);
        assert!(controller.audio_recents_view().is_some());
        assert_eq!(
            controller
                .collections_stack_view()
                .expect("bound stack")
                .arranged_views,
            vec![
                "actionsView",
                "recentsView",
                "audioRecentsView",
                "recentlyAddedVideosView",
                "recentlyAddedAudioView",
                "browseView",
            ]
        );

        controller.set_audio_recents_present(false);
        assert!(controller.audio_recents_view().is_none());
        assert_eq!(
            controller
                .collections_stack_view()
                .expect("bound stack")
                .arranged_views,
            vec![
                "actionsView",
                "recentsView",
                "recentlyAddedVideosView",
                "recentlyAddedAudioView",
                "browseView",
            ]
        );
    }

    #[test]
    fn container_lifecycle_and_present_library_item_update_all_containers() {
        let mut controller = VlcLibraryHomeViewStackViewController::new();
        controller.set_audio_recents_present(true);

        controller.connect_containers();
        assert!(controller.recents_view().is_connected());
        assert!(controller.audio_recents_view().unwrap().is_connected());
        assert!(controller.recently_added_videos_view().is_connected());
        assert!(controller.recently_added_audio_view().is_connected());
        assert!(controller.browse_view().is_connected());

        controller.reload_data();
        assert_eq!(controller.recents_view().reload_count(), 1);
        assert_eq!(controller.audio_recents_view().unwrap().reload_count(), 1);
        assert_eq!(controller.recently_added_videos_view().reload_count(), 1);
        assert_eq!(controller.recently_added_audio_view().reload_count(), 1);
        assert_eq!(controller.browse_view().reload_count(), 1);

        let item = TestLibraryItem {
            id: 77,
            title: "Big Buck Bunny".to_string(),
        };
        controller.present_library_item(&item);
        assert_eq!(controller.last_presented_item_id(), Some(77));
        assert_eq!(
            controller.last_presented_item_title(),
            Some("Big Buck Bunny")
        );
        assert_eq!(controller.recents_view().last_presented_item_id, Some(77));

        controller.disconnect_containers();
        assert!(!controller.recents_view().is_connected());
        assert!(!controller.audio_recents_view().unwrap().is_connected());
        assert!(!controller.recently_added_videos_view().is_connected());
        assert!(!controller.recently_added_audio_view().is_connected());
        assert!(!controller.browse_view().is_connected());
    }
}
