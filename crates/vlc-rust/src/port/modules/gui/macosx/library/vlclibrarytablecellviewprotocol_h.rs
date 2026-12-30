//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCLibraryTableCellViewProtocol.h`
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)
//!
//! Defines the table cell view protocol (`VLCLibraryTableCellViewProtocol`) used by macOS
//! library table cell views to bind a represented media library item (`VLCLibraryRepresentedItem`).

#[allow(unused_imports)]
use crate::prelude::*;

/// Self-contained representation of the forward-declared `@class VLCLibraryRepresentedItem`
/// passed to `VLCLibraryTableCellViewProtocol::setRepresentedItem:`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryRepresentedItem {
    /// Unique identifier of the underlying media library item.
    pub item_id: i64,
    /// Human-readable display title for table cell rendering.
    pub display_string: String,
    /// Optional detail/secondary text (e.g., artist, duration summary, or item count).
    pub detail_string: String,
    /// Duration of the item in VLC ticks (`VLC_TICK_INVALID` if unknown or container).
    pub duration: VlcTick,
    /// Zero-based position inside the parent container (used for playlists where IDs repeat).
    pub position_in_parent: isize,
    /// Associated item metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl VlcLibraryRepresentedItem {
    /// Creates a new represented library item with default metadata and invalid duration.
    pub fn new(item_id: i64, display_string: impl Into<String>) -> Self {
        Self {
            item_id,
            display_string: display_string.into(),
            detail_string: String::new(),
            duration: VLC_TICK_INVALID,
            position_in_parent: 0,
            meta: VlcMeta::new(),
        }
    }

    /// Builder-style helper to set the detail string.
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail_string = detail.into();
        self
    }

    /// Builder-style helper to set the duration in VLC ticks.
    pub const fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Builder-style helper to set the position inside the parent container.
    pub const fn with_position_in_parent(mut self, position: isize) -> Self {
        self.position_in_parent = position;
        self
    }

    /// Returns whether the represented item carries a valid positive duration.
    pub const fn has_valid_duration(&self) -> bool {
        self.duration > VLC_TICK_INVALID
    }
}

/// Pure-Rust equivalent of `@protocol VLCLibraryTableCellViewProtocol<NSObject>`.
///
/// Implementing table cell views accept a `VlcLibraryRepresentedItem` (or `None` when
/// cleared/reused in a table view) and update their bound state accordingly.
pub trait VlcLibraryTableCellViewProtocol {
    /// Mirrors `- (void)setRepresentedItem:(VLCLibraryRepresentedItem *)representedItem;`.
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>);

    /// Convenience helper to clear the cell view's represented item (`nil` in Objective-C).
    fn clear_represented_item(&mut self) {
        self.set_represented_item(None);
    }
}

/// Concrete reusable cell-view binding state implementing [`VlcLibraryTableCellViewProtocol`].
///
/// Models cell reuse in `NSTableView`: tracks the currently bound represented item and how
/// many times `set_represented_item` has transitioned the cell's binding.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLibraryTableCellViewBinding {
    represented_item: Option<VlcLibraryRepresentedItem>,
    update_count: u64,
}

impl VlcLibraryTableCellViewBinding {
    /// Creates an empty cell-view binding with no represented item.
    pub const fn new() -> Self {
        Self {
            represented_item: None,
            update_count: 0,
        }
    }

    /// Returns a reference to the currently bound represented item, if any.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Returns the total number of `set_represented_item` updates applied to this cell view.
    pub const fn update_count(&self) -> u64 {
        self.update_count
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibraryTableCellViewBinding {
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>) {
        self.represented_item = represented_item;
        self.update_count = self.update_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn represented_item_builders_and_duration_validity() {
        let mut item = VlcLibraryRepresentedItem::new(42, "Big Buck Bunny")
            .with_detail("Blender Foundation")
            .with_duration(vlc_tick_from_sec(596))
            .with_position_in_parent(3);
        item.meta.set("artist", "Blender");

        assert_eq!(item.item_id, 42);
        assert_eq!(item.display_string, "Big Buck Bunny");
        assert_eq!(item.detail_string, "Blender Foundation");
        assert_eq!(sec_from_vlc_tick(item.duration), 596);
        assert_eq!(item.position_in_parent, 3);
        assert!(item.has_valid_duration());
        assert_eq!(item.meta.get("artist"), Some("Blender"));

        let default_item = VlcLibraryRepresentedItem::default();
        assert!(!default_item.has_valid_duration());
    }

    #[test]
    fn protocol_set_and_clear_represented_item_transitions() {
        let mut cell = VlcLibraryTableCellViewBinding::new();
        assert!(cell.represented_item().is_none());
        assert_eq!(cell.update_count(), 0);

        let first = VlcLibraryRepresentedItem::new(100, "Track 01");
        cell.set_represented_item(Some(first.clone()));
        assert_eq!(cell.represented_item(), Some(&first));
        assert_eq!(cell.update_count(), 1);

        let second = VlcLibraryRepresentedItem::new(200, "Track 02").with_position_in_parent(1);
        cell.set_represented_item(Some(second.clone()));
        assert_eq!(cell.represented_item(), Some(&second));
        assert_eq!(cell.update_count(), 2);

        cell.clear_represented_item();
        assert!(cell.represented_item().is_none());
        assert_eq!(cell.update_count(), 3);
    }

    #[test]
    fn protocol_works_via_trait_object() {
        let mut cell = VlcLibraryTableCellViewBinding::new();
        {
            let proto: &mut dyn VlcLibraryTableCellViewProtocol = &mut cell;
            proto.set_represented_item(Some(VlcLibraryRepresentedItem::new(7, "Audio Clip")));
        }
        assert_eq!(
            cell.represented_item().map(|item| item.item_id),
            Some(7)
        );
    }
}
