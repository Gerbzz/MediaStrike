//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/library/VLCLibraryCarouselView.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryCarouselView.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike's LGPL-2.1-or-later / GPL-2.0-or-later VLC port)
//!
//! Upstream Objective-C header declares `@interface VLCLibraryCarouselView : VLCCarouselView`
//! inside `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`, importing `views/VLCCarouselView.h`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Objective-C runtime class name declared in `VLCLibraryCarouselView.h`.
pub const VLC_LIBRARY_CAROUSEL_VIEW_CLASS: &str = "VLCLibraryCarouselView";

/// Direct Objective-C superclass imported from `views/VLCCarouselView.h`.
pub const VLC_CAROUSEL_VIEW_SUPERCLASS: &str = "VLCCarouselView";

/// Mirrors the `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` scope of the header.
pub const VLC_LIBRARY_CAROUSEL_NONNULL_ASSUMED: bool = true;

/// Collection view index path (`NSIndexPath` for `NSCollectionView`: `(section, item)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct CarouselIndexPath {
    pub section: usize,
    pub item: usize,
}

impl CarouselIndexPath {
    /// Constructs a new index path for a section and item index.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Edge insets mirroring `NSEdgeInsets` on flow layouts (`VLCLibraryCollectionViewFlowLayout`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselEdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl CarouselEdgeInsets {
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
pub struct CarouselLayoutConfig {
    pub section_inset: CarouselEdgeInsets,
    pub is_library_flow_layout: bool,
}

impl CarouselLayoutConfig {
    /// Creates a library flow layout configuration with the given section insets.
    pub const fn library_flow(section_inset: CarouselEdgeInsets) -> Self {
        Self {
            section_inset,
            is_library_flow_layout: true,
        }
    }
}

/// Input event metadata corresponding to `NSEvent *` passed to context-menu requests.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CarouselInputEvent {
    pub location_x: f64,
    pub location_y: f64,
    pub button_number: u8,
    pub click_count: u32,
}

impl CarouselInputEvent {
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

/// Public interface contract inherited from `VLCCarouselView` (`views/VLCCarouselView.h`).
pub trait VlcCarouselViewInterface {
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
    fn activate_item_at_index_path(&mut self, index_path: CarouselIndexPath) -> VlcResult<()>;

    /// Requests a context menu for the item at `index_path` (`requestContextMenuForItemAtIndexPath:event:`).
    fn request_context_menu_for_item_at_index_path(
        &mut self,
        index_path: CarouselIndexPath,
        event: &CarouselInputEvent,
    ) -> bool;
}

/// State and interface for `VLCLibraryCarouselView : VLCCarouselView`.
///
/// Mirrors the header declaration (`@interface VLCLibraryCarouselView : VLCCarouselView`)
/// together with the inherited `VLCCarouselView` state required to uphold the
/// non-null Objective-C interface contract in pure safe Rust.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCarouselView {
    leading_item_inset: f64,
    item_count: usize,
    visible_capacity: usize,
    current_index: usize,
    last_activated_item: Option<CarouselIndexPath>,
    last_context_menu_request: Option<(CarouselIndexPath, CarouselInputEvent)>,
}

impl Default for VlcLibraryCarouselView {
    fn default() -> Self {
        Self {
            leading_item_inset: 0.0,
            item_count: 0,
            visible_capacity: 1,
            current_index: 0,
            last_activated_item: None,
            last_context_menu_request: None,
        }
    }
}

impl VlcLibraryCarouselView {
    /// Creates an empty `VlcLibraryCarouselView` with default carousel parameters.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `VlcLibraryCarouselView` configured with `item_count` items and
    /// `visible_capacity` visible slots (clamped to at least 1).
    pub fn with_items(item_count: usize, visible_capacity: usize) -> Self {
        Self {
            leading_item_inset: 0.0,
            item_count,
            visible_capacity: visible_capacity.max(1),
            current_index: 0,
            last_activated_item: None,
            last_context_menu_request: None,
        }
    }

    /// Updates total item count and clamps the scroll position within valid bounds.
    pub fn set_item_count(&mut self, item_count: usize) {
        self.item_count = item_count;
        let max_start = self.max_scroll_index();
        if self.current_index > max_start {
            self.current_index = max_start;
        }
    }

    /// Returns the total number of items in the carousel's primary section.
    pub const fn item_count(&self) -> usize {
        self.item_count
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
    pub fn apply_collection_view_layout(&mut self, layout: &CarouselLayoutConfig) {
        if layout.is_library_flow_layout && layout.section_inset.left.is_finite() {
            self.leading_item_inset = layout.section_inset.left.max(0.0);
        }
    }

    /// Returns the most recently activated item index path, if any.
    pub const fn last_activated_item(&self) -> Option<CarouselIndexPath> {
        self.last_activated_item
    }

    /// Returns the most recent context-menu request target and event, if any.
    pub const fn last_context_menu_request(&self) -> Option<(CarouselIndexPath, CarouselInputEvent)> {
        self.last_context_menu_request
    }

    const fn max_scroll_index(&self) -> usize {
        self.item_count.saturating_sub(self.visible_capacity)
    }

    fn validate_index_path(&self, index_path: CarouselIndexPath) -> VlcResult<()> {
        if index_path.section != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid carousel section {}",
                index_path.section
            )));
        }
        if index_path.item >= self.item_count {
            return Err(VlcError::NotFound(format!(
                "carousel item {} out of range (count {})",
                index_path.item, self.item_count
            )));
        }
        Ok(())
    }
}

impl VlcCarouselViewInterface for VlcLibraryCarouselView {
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

    fn activate_item_at_index_path(&mut self, index_path: CarouselIndexPath) -> VlcResult<()> {
        self.validate_index_path(index_path)?;
        self.last_activated_item = Some(index_path);
        Ok(())
    }

    fn request_context_menu_for_item_at_index_path(
        &mut self,
        index_path: CarouselIndexPath,
        event: &CarouselInputEvent,
    ) -> bool {
        if self.validate_index_path(index_path).is_err() {
            return false;
        }
        self.last_context_menu_request = Some((index_path, *event));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_metadata_constants_match_upstream() {
        assert_eq!(VLC_LIBRARY_CAROUSEL_VIEW_CLASS, "VLCLibraryCarouselView");
        assert_eq!(VLC_CAROUSEL_VIEW_SUPERCLASS, "VLCCarouselView");
        assert!(VLC_LIBRARY_CAROUSEL_NONNULL_ASSUMED);
    }

    #[test]
    fn flow_layout_updates_leading_inset_safely() {
        let mut view = VlcLibraryCarouselView::new();
        assert_eq!(view.leading_item_inset(), 0.0);

        let flow = CarouselLayoutConfig::library_flow(CarouselEdgeInsets::new(8.0, 24.0, 8.0, 24.0));
        view.apply_collection_view_layout(&flow);
        assert_eq!(view.leading_item_inset(), 24.0);

        let non_flow = CarouselLayoutConfig {
            section_inset: CarouselEdgeInsets::new(0.0, 99.0, 0.0, 0.0),
            is_library_flow_layout: false,
        };
        view.apply_collection_view_layout(&non_flow);
        assert_eq!(view.leading_item_inset(), 24.0);

        view.set_leading_item_inset(-5.0);
        assert_eq!(view.leading_item_inset(), 0.0);
    }

    #[test]
    fn scroll_bounds_and_stepping_are_enforced() {
        let mut view = VlcLibraryCarouselView::with_items(5, 3);
        assert!(!view.can_scroll_backward());
        assert!(view.can_scroll_forward());
        assert!(!view.scroll_by_one_item_forward(false));

        assert!(view.scroll_by_one_item_forward(true));
        assert_eq!(view.current_index(), 1);
        assert!(view.can_scroll_backward());
        assert!(view.can_scroll_forward());

        assert!(view.scroll_by_one_item_forward(true));
        assert_eq!(view.current_index(), 2);
        assert!(!view.can_scroll_forward());
        assert!(!view.scroll_by_one_item_forward(true));

        assert!(view.scroll_by_one_item_forward(false));
        assert_eq!(view.current_index(), 1);

        view.set_item_count(2);
        assert_eq!(view.current_index(), 0);
        assert!(!view.can_scroll_forward());
    }

    #[test]
    fn activate_and_context_menu_validate_index_paths() {
        let mut view = VlcLibraryCarouselView::with_items(3, 2);
        let valid = CarouselIndexPath::new(0, 2);
        let out_of_range = CarouselIndexPath::new(0, 3);
        let bad_section = CarouselIndexPath::new(1, 0);
        let event = CarouselInputEvent::new(120.0, 48.0, 1, 1);

        assert!(view.activate_item_at_index_path(valid).is_ok());
        assert_eq!(view.last_activated_item(), Some(valid));
        assert!(matches!(
            view.activate_item_at_index_path(out_of_range),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            view.activate_item_at_index_path(bad_section),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(!view.request_context_menu_for_item_at_index_path(out_of_range, &event));
        assert!(view.request_context_menu_for_item_at_index_path(valid, &event));
        assert_eq!(view.last_context_menu_request(), Some((valid, event)));
    }
}
