//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryCollectionViewDelegate.h`
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra `<developer@claudiocambra.com>`
//!
//! Licensed under GPL-2.0-or-later (upstream macOS interface module) /
//! LGPL-2.1-or-later (MediaStrike `vlc-rust` crate provenance).

#[allow(unused_imports)]
use crate::prelude::*;

/// Pure-Rust representation of `NSSize` / `CGSize` used by macOS collection view layouts.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    /// Equivalent to `NSZeroSize` / `CGSizeZero`.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Equivalent to `VLCUIUnits.defaultMediaItemCollectionViewItemSize` (`214 x 258` pt).
    pub const DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE: Self = Self {
        width: 214.0,
        height: 258.0,
    };

    /// Creates a new [`Size`] with the given dimensions.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` when either dimension is zero or negative.
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

impl Default for Size {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Pure-Rust representation of `NSIndexPath` for a sectioned collection view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an [`IndexPath`] for the specified `section` and `item`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Lightweight pure-Rust descriptor representing an `NSCollectionView` instance.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CollectionViewRef {
    pub identifier: String,
    pub section_count: usize,
    pub selection_count: usize,
}

impl CollectionViewRef {
    /// Creates a new [`CollectionViewRef`] with an optional identifier.
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            section_count: 0,
            selection_count: 0,
        }
    }
}

/// Port of `VLCLibraryCollectionViewItemAspectRatio` from `views/VLCUIUnits.h`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcLibraryCollectionViewItemAspectRatio {
    #[default]
    DefaultItem = 0,
    VideoItem = 1,
}

/// Trait capturing the public interface contract of
/// `VLCLibraryCollectionViewDelegate` (`NSCollectionViewDelegate` +
/// `NSCollectionViewDelegateFlowLayout` customization points).
pub trait LibraryCollectionViewDelegate {
    /// Whether item sizes are dynamically computed for the collection view width.
    fn dynamic_item_sizing(&self) -> bool;

    /// Updates `dynamicItemSizing`.
    fn set_dynamic_item_sizing(&mut self, dynamic_item_sizing: bool);

    /// Fixed item size used when `dynamic_item_sizing` is `false`.
    fn static_item_size(&self) -> Size;

    /// Updates `staticItemSize`.
    fn set_static_item_size(&mut self, static_item_size: Size);

    /// Default aspect ratio applied to collection view items.
    fn items_aspect_ratio(&self) -> VlcLibraryCollectionViewItemAspectRatio;

    /// Updates `itemsAspectRatio`.
    fn set_items_aspect_ratio(&mut self, items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio);

    /// Port of `- (BOOL)collectionView:(NSCollectionView *)collectionView
    /// showsInlineDetailsForItemAtIndexPath:(NSIndexPath *)indexPath`.
    fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &CollectionViewRef,
        index_path: IndexPath,
    ) -> bool;
}

/// Pure-Rust port of `@interface VLCLibraryCollectionViewDelegate`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryCollectionViewDelegate {
    /// `@property (readwrite, assign) BOOL dynamicItemSizing;`
    pub dynamic_item_sizing: bool,
    /// `@property (readwrite, assign) NSSize staticItemSize;`
    pub static_item_size: Size,
    /// `@property (readwrite, assign) VLCLibraryCollectionViewItemAspectRatio itemsAspectRatio;`
    pub items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio,
}

impl Default for VlcLibraryCollectionViewDelegate {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryCollectionViewDelegate {
    /// Initializes the delegate with VLC's upstream default sizing and aspect ratio.
    pub const fn new() -> Self {
        Self {
            dynamic_item_sizing: true,
            static_item_size: Size::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE,
            items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio::DefaultItem,
        }
    }

    /// Resolves the item size when static sizing is active, returning `None`
    /// if dynamic layout sizing should be queried from `VLCUIUnits`.
    pub const fn resolve_static_item_size(&self) -> Option<Size> {
        if self.dynamic_item_sizing {
            None
        } else {
            Some(self.static_item_size)
        }
    }

    /// Returns whether inline detail expansion is shown for the item at `index_path`.
    pub fn shows_inline_details_for_item_at_index_path(
        &self,
        _collection_view: &CollectionViewRef,
        _index_path: IndexPath,
    ) -> bool {
        true
    }
}

impl LibraryCollectionViewDelegate for VlcLibraryCollectionViewDelegate {
    fn dynamic_item_sizing(&self) -> bool {
        self.dynamic_item_sizing
    }

    fn set_dynamic_item_sizing(&mut self, dynamic_item_sizing: bool) {
        self.dynamic_item_sizing = dynamic_item_sizing;
    }

    fn static_item_size(&self) -> Size {
        self.static_item_size
    }

    fn set_static_item_size(&mut self, static_item_size: Size) {
        self.static_item_size = static_item_size;
    }

    fn items_aspect_ratio(&self) -> VlcLibraryCollectionViewItemAspectRatio {
        self.items_aspect_ratio
    }

    fn set_items_aspect_ratio(&mut self, items_aspect_ratio: VlcLibraryCollectionViewItemAspectRatio) {
        self.items_aspect_ratio = items_aspect_ratio;
    }

    fn shows_inline_details_for_item_at_index_path(
        &self,
        collection_view: &CollectionViewRef,
        index_path: IndexPath,
    ) -> bool {
        VlcLibraryCollectionViewDelegate::shows_inline_details_for_item_at_index_path(
            self,
            collection_view,
            index_path,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_delegate_matches_upstream_defaults() {
        let delegate = VlcLibraryCollectionViewDelegate::new();
        assert!(delegate.dynamic_item_sizing);
        assert_eq!(
            delegate.static_item_size,
            Size::DEFAULT_MEDIA_ITEM_COLLECTION_VIEW_ITEM_SIZE
        );
        assert_eq!(
            delegate.items_aspect_ratio,
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem
        );
        assert_eq!(delegate.resolve_static_item_size(), None);
    }

    #[test]
    fn delegate_trait_properties_and_static_sizing_work() {
        let mut delegate = VlcLibraryCollectionViewDelegate::default();
        let boxed: &mut dyn LibraryCollectionViewDelegate = &mut delegate;

        boxed.set_dynamic_item_sizing(false);
        boxed.set_static_item_size(Size::new(320.0, 240.0));
        boxed.set_items_aspect_ratio(VlcLibraryCollectionViewItemAspectRatio::VideoItem);

        assert!(!boxed.dynamic_item_sizing());
        assert_eq!(boxed.static_item_size(), Size::new(320.0, 240.0));
        assert_eq!(
            boxed.items_aspect_ratio(),
            VlcLibraryCollectionViewItemAspectRatio::VideoItem
        );
        assert_eq!(
            delegate.resolve_static_item_size(),
            Some(Size::new(320.0, 240.0))
        );
    }

    #[test]
    fn inline_details_and_aspect_ratio_discriminants() {
        let delegate = VlcLibraryCollectionViewDelegate::new();
        let collection_view = CollectionViewRef::new("VLCLibraryVideoCollectionView");

        assert!(delegate.shows_inline_details_for_item_at_index_path(
            &collection_view,
            IndexPath::new(0, 0),
        ));
        assert!(delegate.shows_inline_details_for_item_at_index_path(
            &collection_view,
            IndexPath::new(2, 15),
        ));
        assert_eq!(
            VlcLibraryCollectionViewItemAspectRatio::DefaultItem as usize,
            0
        );
        assert_eq!(
            VlcLibraryCollectionViewItemAspectRatio::VideoItem as usize,
            1
        );
    }
}
