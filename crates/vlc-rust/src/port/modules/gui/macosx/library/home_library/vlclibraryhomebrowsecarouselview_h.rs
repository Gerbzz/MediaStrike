//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/library/home-library/VLCLibraryHomeBrowseCarouselView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeBrowseCarouselView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)
//!
//! Upstream Objective-C header declares
//! `@interface VLCLibraryHomeBrowseCarouselView : VLCLibraryCarouselView`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, importing
//! `library/VLCLibraryCarouselView.h`.

use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryHomeBrowseCarouselView.h`.
pub const VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_CLASS: &str = "VLCLibraryHomeBrowseCarouselView";

/// Direct Objective-C superclass imported from `library/VLCLibraryCarouselView.h`.
pub const VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_SUPERCLASS: &str = "VLCLibraryCarouselView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_HOME_BROWSE_CAROUSEL_NONNULL_ASSUMED: bool = true;

/// Collection view index path (`NSIndexPath` for `NSCollectionView`: `(section, item)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct HomeBrowseCarouselIndexPath {
    /// Zero-based section index.
    pub section: usize,
    /// Zero-based item index within the section.
    pub item: usize,
}

impl HomeBrowseCarouselIndexPath {
    /// Constructs a new index path for a section and item index.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Edge insets mirroring `NSEdgeInsets` on flow layouts (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct HomeBrowseCarouselEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl HomeBrowseCarouselEdgeInsets {
    /// Creates edge insets with explicit margins.
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Lightweight layout descriptor corresponding to `NSCollectionViewLayout` /
/// `VLCLibraryCollectionViewFlowLayout` attributes consumed by the carousel.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct HomeBrowseCarouselLayoutConfig {
    pub section_inset: HomeBrowseCarouselEdgeInsets,
    pub is_library_flow_layout: bool,
}

impl HomeBrowseCarouselLayoutConfig {
    /// Creates a library flow layout configuration with the given section insets.
    pub const fn library_flow(section_inset: HomeBrowseCarouselEdgeInsets) -> Self {
        Self {
            section_inset,
            is_library_flow_layout: true,
        }
    }
}

/// Input event metadata corresponding to `NSEvent *` passed to context-menu requests.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct HomeBrowseCarouselInputEvent {
    pub location_x: f64,
    pub location_y: f64,
    pub button_number: u8,
    pub click_count: u32,
}

impl HomeBrowseCarouselInputEvent {
    /// Creates a new input event descriptor.
    pub const fn new(
        location_x: f64,
        location_y: f64,
        button_number: u8,
        click_count: u32,
    ) -> Self {
        Self {
            location_x,
            location_y,
            button_number,
            click_count,
        }
    }
}

/// State of a browse item view (`VLCLibraryHomeViewBrowseCarouselItemView`) hosted in the carousel.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HomeBrowseCarouselItemState {
    /// Display title or identifier of the browse item.
    pub title: String,
    /// Number of `performClick:` activations dispatched to this item.
    pub click_count: u64,
}

impl HomeBrowseCarouselItemState {
    /// Creates a new browse item state with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            click_count: 0,
        }
    }

    /// Simulates `performClick:` on the browse item view.
    pub fn perform_click(&mut self) {
        self.click_count = self.click_count.saturating_add(1);
    }
}

/// Public interface contract inherited from `VLCLibraryCarouselView` / `VLCCarouselView`.
pub trait VlcHomeBrowseCarouselViewInterface {
    /// Leading inset applied before the first visible carousel item (`leadingItemInset`).
    fn leading_item_inset(&self) -> f64;

    /// Updates `leadingItemInset`.
    fn set_leading_item_inset(&mut self, inset: f64);

    /// Whether the carousel can scroll backward (`canScrollBackward`).
    fn can_scroll_backward(&self) -> bool;

    /// Whether the carousel can scroll forward (`canScrollForward`).
    fn can_scroll_forward(&self) -> bool;

    /// Scrolls the carousel by one item forward (`forward = true`) or backward (`forward = false`).
    fn scroll_by_one_item_forward(&mut self, forward: bool) -> bool;

    /// Activates the item at `index_path` (`activateItemAtIndexPath:`).
    fn activate_item_at_index_path(
        &mut self,
        index_path: HomeBrowseCarouselIndexPath,
    ) -> VlcResult<()>;

    /// Requests a context menu for the item at `index_path`
    /// (`requestContextMenuForItemAtIndexPath:event:`).
    fn request_context_menu_for_item_at_index_path(
        &mut self,
        index_path: HomeBrowseCarouselIndexPath,
        event: &HomeBrowseCarouselInputEvent,
    ) -> bool;
}

/// Pure-Rust representation of `VLCLibraryHomeBrowseCarouselView : VLCLibraryCarouselView`.
///
/// Mirrors the header declaration (`@interface VLCLibraryHomeBrowseCarouselView : VLCLibraryCarouselView`)
/// together with its inherited `VLCLibraryCarouselView` scroll/layout state and home-browse
/// item activation semantics.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeBrowseCarouselView {
    leading_item_inset: f64,
    section_count: usize,
    items: Vec<HomeBrowseCarouselItemState>,
    visible_capacity: usize,
    current_index: usize,
    last_activated_item: Option<HomeBrowseCarouselIndexPath>,
}

/// Exact-case upstream type alias for `VLCLibraryHomeBrowseCarouselView`.
#[allow(non_camel_case_types)]
pub type VLCLibraryHomeBrowseCarouselView = VlcLibraryHomeBrowseCarouselView;

impl Default for VlcLibraryHomeBrowseCarouselView {
    fn default() -> Self {
        Self {
            leading_item_inset: 0.0,
            section_count: 1,
            items: Vec::new(),
            visible_capacity: 1,
            current_index: 0,
            last_activated_item: None,
        }
    }
}

impl VlcLibraryHomeBrowseCarouselView {
    /// Creates an empty `VlcLibraryHomeBrowseCarouselView` with one primary section.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VlcLibraryHomeBrowseCarouselView` populated with `item_count` items and
    /// `visible_capacity` visible slots (clamped to at least 1).
    pub fn with_items(item_count: usize, visible_capacity: usize) -> Self {
        let items = (0..item_count)
            .map(|idx| HomeBrowseCarouselItemState::new(format!("BrowseItem{idx}")))
            .collect();
        Self {
            leading_item_inset: 0.0,
            section_count: usize::from(item_count > 0),
            items,
            visible_capacity: visible_capacity.max(1),
            current_index: 0,
            last_activated_item: None,
        }
    }

    /// Replaces the browse items in section `0` and clamps the scroll position.
    pub fn set_items(&mut self, items: Vec<HomeBrowseCarouselItemState>) {
        self.items = items;
        if self.items.is_empty() {
            self.current_index = 0;
            self.last_activated_item = None;
        } else {
            if self.section_count == 0 {
                self.section_count = 1;
            }
            let max_start = self.max_scroll_index();
            if self.current_index > max_start {
                self.current_index = max_start;
            }
            if let Some(last) = self.last_activated_item {
                if last.item >= self.items.len() {
                    self.last_activated_item = None;
                }
            }
        }
    }

    /// Updates the reported section count (`numberOfSections`).
    pub fn set_section_count(&mut self, section_count: usize) {
        self.section_count = section_count;
    }

    /// Returns the number of sections (`numberOfSections`).
    pub const fn section_count(&self) -> usize {
        self.section_count
    }

    /// Returns the total number of items in section `0` (`numberOfItemsInSection:0`).
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// Returns a slice of the browse items in section `0`.
    pub fn items(&self) -> &[HomeBrowseCarouselItemState] {
        &self.items
    }

    /// Returns the current leading item scroll index.
    pub const fn current_index(&self) -> usize {
        self.current_index
    }

    /// Returns the number of visible item slots.
    pub const fn visible_capacity(&self) -> usize {
        self.visible_capacity
    }

    /// Applies layout configuration (`setCollectionViewLayout:`), synchronizing
    /// `leading_item_inset` when `is_library_flow_layout` is true.
    pub fn apply_collection_view_layout(&mut self, layout: &HomeBrowseCarouselLayoutConfig) {
        if layout.is_library_flow_layout && layout.section_inset.left.is_finite() {
            self.leading_item_inset = layout.section_inset.left.max(0.0);
        }
    }

    /// Returns the most recently activated item index path, if any.
    pub const fn last_activated_item(&self) -> Option<HomeBrowseCarouselIndexPath> {
        self.last_activated_item
    }

    fn max_scroll_index(&self) -> usize {
        self.items.len().saturating_sub(self.visible_capacity)
    }

    fn validate_index_path(&self, index_path: HomeBrowseCarouselIndexPath) -> VlcResult<()> {
        if self.section_count == 0 {
            return Err(VlcError::InvalidArg(
                "carousel has no sections".to_string(),
            ));
        }
        if index_path.section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid carousel section {}",
                index_path.section
            )));
        }
        if index_path.item >= self.items.len() {
            return Err(VlcError::NotFound(format!(
                "carousel item {} out of range (count {})",
                index_path.item,
                self.items.len()
            )));
        }
        Ok(())
    }
}

impl VlcHomeBrowseCarouselViewInterface for VlcLibraryHomeBrowseCarouselView {
    fn leading_item_inset(&self) -> f64 {
        self.leading_item_inset
    }

    fn set_leading_item_inset(&mut self, inset: f64) {
        if inset.is_finite() {
            self.leading_item_inset = inset.max(0.0);
        }
    }

    fn can_scroll_backward(&self) -> bool {
        self.current_index > 0
    }

    fn can_scroll_forward(&self) -> bool {
        self.current_index < self.max_scroll_index()
    }

    fn scroll_by_one_item_forward(&mut self, forward: bool) -> bool {
        if forward {
            if !self.can_scroll_forward() {
                return false;
            }
            self.current_index += 1;
            true
        } else {
            if !self.can_scroll_backward() {
                return false;
            }
            self.current_index -= 1;
            true
        }
    }

    fn activate_item_at_index_path(
        &mut self,
        index_path: HomeBrowseCarouselIndexPath,
    ) -> VlcResult<()> {
        self.validate_index_path(index_path)?;
        self.items[index_path.item].perform_click();
        self.last_activated_item = Some(index_path);
        Ok(())
    }

    /// Home browse carousel items do not open a context menu (`return NO`).
    fn request_context_menu_for_item_at_index_path(
        &mut self,
        _index_path: HomeBrowseCarouselIndexPath,
        _event: &HomeBrowseCarouselInputEvent,
    ) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_metadata_constants_match_upstream() {
        assert_eq!(
            VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_CLASS,
            "VLCLibraryHomeBrowseCarouselView"
        );
        assert_eq!(
            VLC_LIBRARY_HOME_BROWSE_CAROUSEL_VIEW_SUPERCLASS,
            "VLCLibraryCarouselView"
        );
        assert!(VLC_LIBRARY_HOME_BROWSE_CAROUSEL_NONNULL_ASSUMED);
    }

    #[test]
    fn flow_layout_and_scroll_bounds_behave_safely() {
        let mut view = VlcLibraryHomeBrowseCarouselView::with_items(4, 2);
        assert_eq!(view.leading_item_inset(), 0.0);

        let flow = HomeBrowseCarouselLayoutConfig::library_flow(HomeBrowseCarouselEdgeInsets::new(
            4.0, 20.0, 4.0, 20.0,
        ));
        view.apply_collection_view_layout(&flow);
        assert_eq!(view.leading_item_inset(), 20.0);

        view.set_leading_item_inset(-12.0);
        assert_eq!(view.leading_item_inset(), 0.0);

        assert!(!view.can_scroll_backward());
        assert!(view.can_scroll_forward());
        assert!(!view.scroll_by_one_item_forward(false));

        assert!(view.scroll_by_one_item_forward(true));
        assert!(view.scroll_by_one_item_forward(true));
        assert_eq!(view.current_index(), 2);
        assert!(!view.can_scroll_forward());
        assert!(!view.scroll_by_one_item_forward(true));
        assert!(view.scroll_by_one_item_forward(false));
        assert_eq!(view.current_index(), 1);
    }

    #[test]
    fn activate_item_validates_bounds_and_dispatches_click() {
        let mut view = VlcLibraryHomeBrowseCarouselView::with_items(3, 2);
        let target = HomeBrowseCarouselIndexPath::new(0, 1);

        assert!(view.activate_item_at_index_path(target).is_ok());
        assert_eq!(view.last_activated_item(), Some(target));
        assert_eq!(view.items()[1].click_count, 1);

        let out_of_range = HomeBrowseCarouselIndexPath::new(0, 3);
        assert!(matches!(
            view.activate_item_at_index_path(out_of_range),
            Err(VlcError::NotFound(_))
        ));

        let invalid_section = HomeBrowseCarouselIndexPath::new(1, 0);
        assert!(matches!(
            view.activate_item_at_index_path(invalid_section),
            Err(VlcError::InvalidArg(_))
        ));

        view.set_section_count(0);
        assert!(matches!(
            view.activate_item_at_index_path(target),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn context_menu_requests_are_always_declined() {
        let mut view = VLCLibraryHomeBrowseCarouselView::with_items(2, 2);
        let valid = HomeBrowseCarouselIndexPath::new(0, 0);
        let event = HomeBrowseCarouselInputEvent::new(64.0, 32.0, 1, 1);

        assert!(!view.request_context_menu_for_item_at_index_path(valid, &event));
    }
}
