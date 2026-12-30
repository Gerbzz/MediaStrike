//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryRepresentedItemCollectionViewItem.h`.
//!
//! Upstream file: `videolan/vlc` — `modules/gui/macosx/library/VLCLibraryRepresentedItemCollectionViewItem.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Serhii Bykov <esphynox@gmail.com>
//!
//! Preserves upstream GPL-2.0-or-later (and VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//! licensing provenance.

use std::sync::Arc;

use crate::prelude::*;

/// Forward-declared represented media library item (`@class VLCLibraryRepresentedItem`).
///
/// Models the strongly referenced item held by collection view items conforming
/// to [`VlcLibraryRepresentedItemCollectionViewItem`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    /// Optional stable library identifier for the represented item.
    pub identifier: Option<String>,
    /// Metadata fields associated with this represented item.
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates an empty represented item with no identifier and empty metadata.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a represented item initialized with an identifier.
    pub fn with_identifier(identifier: impl Into<String>) -> Self {
        Self {
            identifier: Some(identifier.into()),
            meta: VlcMeta::new(),
        }
    }

    /// Creates a represented item initialized with an identifier and metadata.
    pub fn with_meta(identifier: impl Into<String>, meta: VlcMeta) -> Self {
        Self {
            identifier: Some(identifier.into()),
            meta,
        }
    }
}

/// Pure-Rust equivalent of `@protocol VLCLibraryRepresentedItemCollectionViewItem <NSObject>`.
///
/// Upstream declares:
/// `@property (readwrite, strong, nonatomic, nullable) VLCLibraryRepresentedItem *representedItem;`
///
/// In Rust, `strong` + `nullable` maps to `Option<Arc<VlcLibraryRepresentedItem>>`,
/// and `readwrite` + `nonatomic` maps to `&self` getter / `&mut self` setter methods.
pub trait VlcLibraryRepresentedItemCollectionViewItem {
    /// Returns the strongly referenced represented item (`representedItem`), if set.
    fn represented_item(&self) -> Option<&Arc<VlcLibraryRepresentedItem>>;

    /// Sets or clears the represented item (`setRepresentedItem:`).
    fn set_represented_item(&mut self, item: Option<Arc<VlcLibraryRepresentedItem>>);

    /// Clears the current represented item (`representedItem = nil`).
    fn clear_represented_item(&mut self) {
        self.set_represented_item(None);
    }

    /// Returns `true` when a non-null represented item is assigned.
    fn has_represented_item(&self) -> bool {
        self.represented_item().is_some()
    }
}

/// Default property-slot implementation of [`VlcLibraryRepresentedItemCollectionViewItem`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItemSlot {
    represented_item: Option<Arc<VlcLibraryRepresentedItem>>,
}

impl VlcLibraryRepresentedItemSlot {
    /// Creates a new empty slot with `representedItem == None`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new slot pre-populated with a represented item.
    pub fn with_item(item: Arc<VlcLibraryRepresentedItem>) -> Self {
        Self {
            represented_item: Some(item),
        }
    }
}

impl VlcLibraryRepresentedItemCollectionViewItem for VlcLibraryRepresentedItemSlot {
    fn represented_item(&self) -> Option<&Arc<VlcLibraryRepresentedItem>> {
        self.represented_item.as_ref()
    }

    fn set_represented_item(&mut self, item: Option<Arc<VlcLibraryRepresentedItem>>) {
        self.represented_item = item;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_slot_is_nullable_and_empty() {
        let slot = VlcLibraryRepresentedItemSlot::new();
        assert!(slot.represented_item().is_none());
        assert!(!slot.has_represented_item());
    }

    #[test]
    fn set_replace_and_clear_represented_item() {
        let mut slot = VlcLibraryRepresentedItemSlot::new();
        let first = Arc::new(VlcLibraryRepresentedItem::with_identifier("album-01"));
        let second = Arc::new(VlcLibraryRepresentedItem::with_identifier("album-02"));

        slot.set_represented_item(Some(Arc::clone(&first)));
        assert!(slot.has_represented_item());
        assert_eq!(
            slot.represented_item().and_then(|item| item.identifier.as_deref()),
            Some("album-01")
        );

        slot.set_represented_item(Some(second));
        assert_eq!(
            slot.represented_item().and_then(|item| item.identifier.as_deref()),
            Some("album-02")
        );

        slot.clear_represented_item();
        assert!(slot.represented_item().is_none());
        assert!(!slot.has_represented_item());
    }

    #[test]
    fn strong_reference_semantics_share_ownership() {
        let item = Arc::new(VlcLibraryRepresentedItem::with_identifier("media-42"));
        assert_eq!(Arc::strong_count(&item), 1);

        let slot_a = VlcLibraryRepresentedItemSlot::with_item(Arc::clone(&item));
        let mut slot_b = VlcLibraryRepresentedItemSlot::new();
        slot_b.set_represented_item(Some(Arc::clone(&item)));
        assert_eq!(Arc::strong_count(&item), 3);

        slot_b.clear_represented_item();
        assert_eq!(Arc::strong_count(&item), 2);
        assert_eq!(slot_a.represented_item().map(Arc::as_ref), Some(item.as_ref()));
    }

    #[test]
    fn represented_item_preserves_meta_fields() {
        let mut meta = VlcMeta::new();
        meta.set("title", "Symphony No. 5");
        meta.set("artist", "VLC Orchestra");

        let item = Arc::new(VlcLibraryRepresentedItem::with_meta("track-5", meta));
        let slot = VlcLibraryRepresentedItemSlot::with_item(item);

        let stored = slot.represented_item().expect("item should be present");
        assert_eq!(stored.identifier.as_deref(), Some("track-5"));
        assert_eq!(stored.meta.get("title"), Some("Symphony No. 5"));
        assert_eq!(stored.meta.get("artist"), Some("VLC Orchestra"));
    }
}
