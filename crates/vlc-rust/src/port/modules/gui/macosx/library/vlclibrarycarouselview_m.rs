//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryCarouselView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCarouselView.m` (and `VLCLibraryCarouselView.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Identifier matching `VLCLibraryCarouselCollectionViewItemIdentifier`.
pub const VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCLibraryCarouselCollectionViewItemIdentifier";

/// Index path identifying a section and item within a collection view (`NSIndexPath`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates a new `IndexPath` for the given `section` and `item` indices.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Edge insets matching Cocoa's `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    /// Creates uniform or explicit edge insets.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Lightweight event descriptor modeling Cocoa's `NSEvent` passed to context-menu actions.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CarouselEvent {
    pub location_x: f64,
    pub location_y: f64,
    pub timestamp: VlcTick,
    pub button_number: i32,
    pub modifier_flags: u64,
}

impl Default for CarouselEvent {
    fn default() -> Self {
        Self {
            location_x: 0.0,
            location_y: 0.0,
            timestamp: VLC_TICK_INVALID,
            button_number: 1,
            modifier_flags: 0,
        }
    }
}

impl CarouselEvent {
    /// Creates a new `CarouselEvent` at `(location_x, location_y)` with the given `timestamp`.
    pub const fn new(location_x: f64, location_y: f64, timestamp: VlcTick) -> Self {
        Self {
            location_x,
            location_y,
            timestamp,
            button_number: 1,
            modifier_flags: 0,
        }
    }
}

/// Flow layout state mirroring `VLCLibraryCollectionViewFlowLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryCollectionViewFlowLayout {
    pub section_inset: EdgeInsets,
    pub selected_index_path: Option<IndexPath>,
}

impl VlcLibraryCollectionViewFlowLayout {
    /// Creates a new `VlcLibraryCollectionViewFlowLayout` with the given section insets.
    pub const fn new(section_inset: EdgeInsets) -> Self {
        Self {
            section_inset,
            selected_index_path: None,
        }
    }

    /// Expands the supplementary detail section at `index_path`.
    pub fn expand_detail_section_at_index(&mut self, index_path: IndexPath) {
        self.selected_index_path = Some(index_path);
    }

    /// Collapses the supplementary detail section if `index_path` is currently selected.
    pub fn collapse_detail_section_at_index(&mut self, index_path: IndexPath) {
        if self.selected_index_path == Some(index_path) {
            self.selected_index_path = None;
        }
    }

    /// Resets transient selection state on the layout.
    pub fn reset_layout(&mut self) {
        self.selected_index_path = None;
    }
}

/// Collection view layout variants mirroring `NSCollectionViewLayout` subclasses.
#[derive(Debug, Clone, PartialEq)]
pub enum CollectionViewLayout {
    /// `VLCLibraryCollectionViewFlowLayout` subclass.
    LibraryFlow(VlcLibraryCollectionViewFlowLayout),
    /// Any other `NSCollectionViewLayout` implementation.
    Other { name: String },
}

/// Carousel collection view item mirroring `VLCLibraryCarouselCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCarouselCollectionViewItem {
    pub identifier: String,
    pub represented_item: Option<String>,
    play_count: u64,
    context_menu_events: Vec<CarouselEvent>,
}

impl Default for VlcLibraryCarouselCollectionViewItem {
    fn default() -> Self {
        Self {
            identifier: VLC_LIBRARY_CAROUSEL_COLLECTION_VIEW_ITEM_IDENTIFIER.to_owned(),
            represented_item: None,
            play_count: 0,
            context_menu_events: Vec::new(),
        }
    }
}

impl VlcLibraryCarouselCollectionViewItem {
    /// Creates a carousel item bound to an optional represented media identifier.
    pub fn new(represented_item: Option<String>) -> Self {
        Self {
            represented_item,
            ..Self::default()
        }
    }

    /// Plays the represented library item (`[item playRepresentedItem]`).
    pub fn play_represented_item(&mut self) {
        self.play_count = self.play_count.saturating_add(1);
    }

    /// Opens the context menu for the given event (`[item openContextMenu:event]`).
    pub fn open_context_menu(&mut self, event: &CarouselEvent) {
        self.context_menu_events.push(*event);
    }

    /// Returns the number of times `play_represented_item` has been triggered.
    pub fn play_count(&self) -> u64 {
        self.play_count
    }

    /// Returns the recorded context menu events delivered to this item.
    pub fn context_menu_events(&self) -> &[CarouselEvent] {
        &self.context_menu_events
    }
}

/// Base carousel view state mirroring `VLCCarouselView` (`super`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCarouselView {
    leading_item_inset: f64,
    collection_view_layout: Option<CollectionViewLayout>,
    items: BTreeMap<IndexPath, VlcLibraryCarouselCollectionViewItem>,
}

impl VlcCarouselView {
    /// Creates an empty `VlcCarouselView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the leading item inset (`leadingItemInset`).
    pub fn leading_item_inset(&self) -> f64 {
        self.leading_item_inset
    }

    /// Sets the leading item inset (`self.leadingItemInset = ...`).
    pub fn set_leading_item_inset(&mut self, inset: f64) {
        self.leading_item_inset = inset;
    }

    /// Returns the currently assigned collection view layout, if any.
    pub fn collection_view_layout(&self) -> Option<&CollectionViewLayout> {
        self.collection_view_layout.as_ref()
    }

    /// Base implementation of `-[NSCollectionView setCollectionViewLayout:]`.
    pub fn set_collection_view_layout(&mut self, layout: Option<CollectionViewLayout>) {
        self.collection_view_layout = layout;
    }

    /// Inserts or replaces an item at `index_path`.
    pub fn insert_item(
        &mut self,
        index_path: IndexPath,
        item: VlcLibraryCarouselCollectionViewItem,
    ) {
        self.items.insert(index_path, item);
    }

    /// Removes the item at `index_path`, if present.
    pub fn remove_item(&mut self, index_path: IndexPath) -> Option<VlcLibraryCarouselCollectionViewItem> {
        self.items.remove(&index_path)
    }

    /// Returns an immutable reference to the item at `index_path` (`[self itemAtIndexPath:indexPath]`).
    pub fn item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<&VlcLibraryCarouselCollectionViewItem> {
        self.items.get(&index_path)
    }

    /// Returns a mutable reference to the item at `index_path`.
    pub fn item_at_index_path_mut(
        &mut self,
        index_path: IndexPath,
    ) -> Option<&mut VlcLibraryCarouselCollectionViewItem> {
        self.items.get_mut(&index_path)
    }
}

/// Library carousel collection view mirroring `VLCLibraryCarouselView : VLCCarouselView`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryCarouselView {
    base: VlcCarouselView,
}

impl VlcLibraryCarouselView {
    /// Creates a new `VlcLibraryCarouselView`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a reference to the underlying `VlcCarouselView` state.
    pub fn base(&self) -> &VlcCarouselView {
        &self.base
    }

    /// Returns a mutable reference to the underlying `VlcCarouselView` state.
    pub fn base_mut(&mut self) -> &mut VlcCarouselView {
        &mut self.base
    }

    /// Returns the leading item inset (`leadingItemInset`).
    pub fn leading_item_inset(&self) -> f64 {
        self.base.leading_item_inset()
    }

    /// Returns the active collection view layout, if any.
    pub fn collection_view_layout(&self) -> Option<&CollectionViewLayout> {
        self.base.collection_view_layout()
    }

    /// Inserts or replaces an item at `index_path`.
    pub fn insert_item(
        &mut self,
        index_path: IndexPath,
        item: VlcLibraryCarouselCollectionViewItem,
    ) {
        self.base.insert_item(index_path, item);
    }

    /// Returns an immutable reference to the item at `index_path`.
    pub fn item_at_index_path(
        &self,
        index_path: IndexPath,
    ) -> Option<&VlcLibraryCarouselCollectionViewItem> {
        self.base.item_at_index_path(index_path)
    }

    /// Ports `-[VLCLibraryCarouselView setCollectionViewLayout:]`.
    ///
    /// Delegates to `super` (`VlcCarouselView::set_collection_view_layout`) and,
    /// when `collection_view_layout` is a `VlcLibraryCollectionViewFlowLayout`,
    /// synchronizes `leading_item_inset` to `layout.section_inset.left`.
    pub fn set_collection_view_layout(&mut self, collection_view_layout: Option<CollectionViewLayout>) {
        self.base.set_collection_view_layout(collection_view_layout);

        if let Some(CollectionViewLayout::LibraryFlow(layout)) = self.base.collection_view_layout() {
            let left_inset = layout.section_inset.left;
            self.base.set_leading_item_inset(left_inset);
        }
    }

    /// Ports `-[VLCLibraryCarouselView activateItemAtIndexPath:]`.
    ///
    /// Looks up the item at `index_path` and invokes `play_represented_item` if present.
    pub fn activate_item_at_index_path(&mut self, index_path: IndexPath) {
        if let Some(item) = self.base.item_at_index_path_mut(index_path) {
            item.play_represented_item();
        }
    }

    /// Ports `-[VLCLibraryCarouselView requestContextMenuForItemAtIndexPath:event:]`.
    ///
    /// Returns `false` if no item exists at `index_path`; otherwise opens the item's
    /// context menu with `event` and returns `true`.
    pub fn request_context_menu_for_item_at_index_path(
        &mut self,
        index_path: IndexPath,
        event: &CarouselEvent,
    ) -> bool {
        let Some(item) = self.base.item_at_index_path_mut(index_path) else {
            return false;
        };

        item.open_context_menu(event);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_collection_view_layout_updates_leading_inset_for_library_flow() {
        let mut view = VlcLibraryCarouselView::new();
        assert_eq!(view.leading_item_inset(), 0.0);

        let flow = VlcLibraryCollectionViewFlowLayout::new(EdgeInsets::new(10.0, 24.0, 10.0, 24.0));
        view.set_collection_view_layout(Some(CollectionViewLayout::LibraryFlow(flow.clone())));

        assert_eq!(view.leading_item_inset(), 24.0);
        assert_eq!(
            view.collection_view_layout(),
            Some(&CollectionViewLayout::LibraryFlow(flow))
        );
    }

    #[test]
    fn set_collection_view_layout_preserves_leading_inset_for_other_layouts() {
        let mut view = VlcLibraryCarouselView::new();
        let flow = VlcLibraryCollectionViewFlowLayout::new(EdgeInsets::new(0.0, 18.5, 0.0, 18.5));
        view.set_collection_view_layout(Some(CollectionViewLayout::LibraryFlow(flow)));
        assert_eq!(view.leading_item_inset(), 18.5);

        view.set_collection_view_layout(Some(CollectionViewLayout::Other {
            name: "NSCollectionViewGridLayout".to_owned(),
        }));
        assert_eq!(view.leading_item_inset(), 18.5);

        view.set_collection_view_layout(None);
        assert_eq!(view.leading_item_inset(), 18.5);
        assert!(view.collection_view_layout().is_none());
    }

    #[test]
    fn activate_item_at_index_path_plays_item_and_ignores_missing() {
        let mut view = VlcLibraryCarouselView::new();
        let target = IndexPath::new(0, 2);
        view.insert_item(
            target,
            VlcLibraryCarouselCollectionViewItem::new(Some("media://track/42".to_owned())),
        );

        view.activate_item_at_index_path(target);
        view.activate_item_at_index_path(IndexPath::new(0, 99));

        let item = view.item_at_index_path(target).expect("item should exist");
        assert_eq!(item.play_count(), 1);
        assert_eq!(item.represented_item.as_deref(), Some("media://track/42"));
    }

    #[test]
    fn request_context_menu_returns_false_when_missing_and_true_when_present() {
        let mut view = VlcLibraryCarouselView::new();
        let missing = IndexPath::new(0, 0);
        let event = CarouselEvent::new(120.0, 64.0, vlc_tick_from_sec(5));

        assert!(!view.request_context_menu_for_item_at_index_path(missing, &event));

        let present = IndexPath::new(1, 3);
        view.insert_item(
            present,
            VlcLibraryCarouselCollectionViewItem::new(Some("media://album/7".to_owned())),
        );

        assert!(view.request_context_menu_for_item_at_index_path(present, &event));

        let item = view.item_at_index_path(present).expect("item should exist");
        assert_eq!(item.context_menu_events(), &[event]);
    }
}
