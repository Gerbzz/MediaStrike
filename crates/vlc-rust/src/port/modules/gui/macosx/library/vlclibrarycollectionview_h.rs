//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryCollectionView.h`
//!
//! Upstream copyright & license:
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;

/// Notification name posted when library collection view items are adjusted to be bigger
/// (`VLCLibraryCollectionViewItemAdjustmentBigger`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER: &str =
    "VLCLibraryCollectionViewItemAdjustmentBigger";

/// Notification name posted when library collection view items are adjusted to be smaller
/// (`VLCLibraryCollectionViewItemAdjustmentSmaller`).
pub const VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER: &str =
    "VLCLibraryCollectionViewItemAdjustmentSmaller";

/// Upstream Objective-C symbol alias for [`VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryCollectionViewItemAdjustmentBigger: &str =
    VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER;

/// Upstream Objective-C symbol alias for [`VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER`].
#[allow(non_upper_case_globals)]
pub const VLCLibraryCollectionViewItemAdjustmentSmaller: &str =
    VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER;

/// Typed representation of the collection view item size adjustment notifications
/// declared in `VLCLibraryCollectionView.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryCollectionViewItemAdjustment {
    Bigger,
    Smaller,
}

impl LibraryCollectionViewItemAdjustment {
    /// Returns the Cocoa `NSNotificationName` string corresponding to this adjustment.
    pub const fn notification_name(self) -> &'static str {
        match self {
            Self::Bigger => VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER,
            Self::Smaller => VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER,
        }
    }

    /// Parses an `NSNotificationName` string into a [`LibraryCollectionViewItemAdjustment`].
    pub fn from_notification_name(name: &str) -> Option<Self> {
        match name {
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER => Some(Self::Bigger),
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER => Some(Self::Smaller),
            _ => None,
        }
    }

    /// Returns the signed adjustment step delta (`-1` for bigger items / fewer per row,
    /// `+1` for smaller items / more per row), matching VLC's macOS library sizing convention.
    pub const fn step_delta(self) -> isize {
        match self {
            Self::Bigger => -1,
            Self::Smaller => 1,
        }
    }
}

impl fmt::Display for LibraryCollectionViewItemAdjustment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.notification_name())
    }
}

/// Trait interface representing AppKit `NSCollectionView` layout invalidation hooks
/// inherited by `VLCLibraryCollectionView`.
pub trait NsCollectionViewInterface {
    /// Marks the collection view layout as needing recalculation.
    fn invalidate_layout(&mut self);

    /// Performs a layout pass on the collection view.
    fn layout(&mut self);
}

/// Pure-Rust representation of `@interface VLCLibraryCollectionView : NSCollectionView`
/// declared in `modules/gui/macosx/library/VLCLibraryCollectionView.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryCollectionView {
    layout_valid: bool,
    layout_invalidation_count: u64,
    item_adjustment: isize,
}

impl Default for VLCLibraryCollectionView {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryCollectionView {
    /// Creates a new `VLCLibraryCollectionView` instance.
    pub const fn new() -> Self {
        Self {
            layout_valid: true,
            layout_invalidation_count: 0,
            item_adjustment: 0,
        }
    }

    /// Returns whether the collection view layout is currently valid.
    pub const fn is_layout_valid(&self) -> bool {
        self.layout_valid
    }

    /// Returns the number of times the collection view layout has been invalidated.
    pub const fn layout_invalidation_count(&self) -> u64 {
        self.layout_invalidation_count
    }

    /// Returns the current item size adjustment offset.
    pub const fn item_adjustment(&self) -> isize {
        self.item_adjustment
    }

    /// Applies an item size adjustment and invalidates the layout, returning the
    /// corresponding notification name to post.
    pub fn apply_item_adjustment(
        &mut self,
        adjustment: LibraryCollectionViewItemAdjustment,
    ) -> &'static str {
        self.item_adjustment = self.item_adjustment.saturating_add(adjustment.step_delta());
        self.invalidate_layout();
        adjustment.notification_name()
    }
}

impl NsCollectionViewInterface for VLCLibraryCollectionView {
    fn invalidate_layout(&mut self) {
        self.layout_valid = false;
        self.layout_invalidation_count = self.layout_invalidation_count.saturating_add(1);
    }

    fn layout(&mut self) {
        self.invalidate_layout();
        self.layout_valid = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_constants_match_upstream_names() {
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER,
            "VLCLibraryCollectionViewItemAdjustmentBigger"
        );
        assert_eq!(
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER,
            "VLCLibraryCollectionViewItemAdjustmentSmaller"
        );
        assert_eq!(
            VLCLibraryCollectionViewItemAdjustmentBigger,
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_BIGGER
        );
        assert_eq!(
            VLCLibraryCollectionViewItemAdjustmentSmaller,
            VLC_LIBRARY_COLLECTION_VIEW_ITEM_ADJUSTMENT_SMALLER
        );
    }

    #[test]
    fn adjustment_enum_roundtrips_notification_names() {
        assert_eq!(
            LibraryCollectionViewItemAdjustment::from_notification_name(
                VLCLibraryCollectionViewItemAdjustmentBigger
            ),
            Some(LibraryCollectionViewItemAdjustment::Bigger)
        );
        assert_eq!(
            LibraryCollectionViewItemAdjustment::from_notification_name(
                VLCLibraryCollectionViewItemAdjustmentSmaller
            ),
            Some(LibraryCollectionViewItemAdjustment::Smaller)
        );
        assert_eq!(
            LibraryCollectionViewItemAdjustment::from_notification_name("Unknown"),
            None
        );
        assert_eq!(
            LibraryCollectionViewItemAdjustment::Bigger.to_string(),
            VLCLibraryCollectionViewItemAdjustmentBigger
        );
    }

    #[test]
    fn collection_view_layout_and_adjustments_track_state() {
        let mut view = VLCLibraryCollectionView::new();
        assert!(view.is_layout_valid());
        assert_eq!(view.layout_invalidation_count(), 0);
        assert_eq!(view.item_adjustment(), 0);

        let notif_bigger = view.apply_item_adjustment(LibraryCollectionViewItemAdjustment::Bigger);
        assert_eq!(notif_bigger, VLCLibraryCollectionViewItemAdjustmentBigger);
        assert!(!view.is_layout_valid());
        assert_eq!(view.layout_invalidation_count(), 1);
        assert_eq!(view.item_adjustment(), -1);

        view.layout();
        assert!(view.is_layout_valid());
        assert_eq!(view.layout_invalidation_count(), 2);

        let notif_smaller =
            view.apply_item_adjustment(LibraryCollectionViewItemAdjustment::Smaller);
        assert_eq!(notif_smaller, VLCLibraryCollectionViewItemAdjustmentSmaller);
        assert_eq!(view.item_adjustment(), 0);
        assert_eq!(view.layout_invalidation_count(), 3);
    }
}
