//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCInputNodePathControl.h`
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use std::collections::HashMap;

use crate::prelude::*;

/// Lightweight pure-Rust representation of AppKit's `NSPathControlItem` used by
/// `VlcInputNodePathControl` to track display order and accessibility-description keys.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPathControlItem {
    /// Accessibility description on the item's image, used as the unique lookup key.
    pub accessibility_description: String,
    /// Display title shown in the breadcrumb control.
    pub title: String,
}

impl VlcPathControlItem {
    /// Creates a new path control item with the given lookup key and display title.
    pub fn new(
        accessibility_description: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            accessibility_description: accessibility_description.into(),
            title: title.into(),
        }
    }
}

/// Pure-Rust representation of the forward-declared `VLCInputNodePathControlItem`
/// (`NSPathControlItem` subclass bound to a `VLCInputNode`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNodePathControlItem {
    /// Unique non-empty identifier stored on the item's image accessibility description.
    pub accessibility_description: String,
    /// Display title for this breadcrumb segment.
    pub title: String,
    /// Optional input node MRL / identifier associated with this breadcrumb item.
    pub node_mrl: Option<String>,
    /// Optional node metadata snapshot.
    pub meta: VlcMeta,
}

impl VlcInputNodePathControlItem {
    /// Creates a new input-node path control item.
    pub fn new(
        accessibility_description: impl Into<String>,
        title: impl Into<String>,
    ) -> Self {
        Self {
            accessibility_description: accessibility_description.into(),
            title: title.into(),
            node_mrl: None,
            meta: VlcMeta::new(),
        }
    }

    /// Attaches an input node MRL to this path control item.
    pub fn with_node_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.node_mrl = Some(mrl.into());
        self
    }

    /// Converts this item into its base `VlcPathControlItem` representation.
    pub fn as_path_control_item(&self) -> VlcPathControlItem {
        VlcPathControlItem::new(&self.accessibility_description, &self.title)
    }
}

impl From<&VlcInputNodePathControlItem> for VlcPathControlItem {
    fn from(item: &VlcInputNodePathControlItem) -> Self {
        item.as_path_control_item()
    }
}

/// Pure-Rust port of `VLCInputNodePathControl` (`NSPathControl` subclass).
///
/// Maintains a breadcrumb sequence of path items alongside a lookup dictionary
/// keyed by each item's non-empty accessibility description so navigation state
/// can be snapshotted and restored in display order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputNodePathControl {
    input_node_path_control_items: HashMap<String, VlcInputNodePathControlItem>,
    path_items: Vec<VlcPathControlItem>,
}

impl VlcInputNodePathControl {
    /// Creates an empty `VlcInputNodePathControl`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the backing lookup table mapping accessibility descriptions to
    /// `VlcInputNodePathControlItem` instances.
    ///
    /// Mirrors `@property (readonly) NSMutableDictionary<NSString *, VLCInputNodePathControlItem *> *inputNodePathControlItems`.
    pub fn input_node_path_control_items(&self) -> &HashMap<String, VlcInputNodePathControlItem> {
        &self.input_node_path_control_items
    }

    /// Returns the underlying `NSPathControl.pathItems` slice in display order.
    pub fn path_items(&self) -> &[VlcPathControlItem] {
        &self.path_items
    }

    /// The path items in display order, resolved back to their
    /// `VlcInputNodePathControlItem` instances. Used to snapshot the full
    /// breadcrumb for a navigation state so it can be restored later.
    ///
    /// Mirrors `@property (readonly) NSArray<VLCInputNodePathControlItem *> *orderedInputNodePathControlItems`.
    pub fn ordered_input_node_path_control_items(&self) -> Vec<&VlcInputNodePathControlItem> {
        self.path_items
            .iter()
            .filter_map(|item| {
                self.input_node_path_control_items
                    .get(&item.accessibility_description)
            })
            .collect()
    }

    /// Appends an input node path control item to both the backing lookup table
    /// and the display-order breadcrumb list.
    ///
    /// Returns `Err(VlcError::InvalidArg)` if `accessibility_description` is empty,
    /// mirroring the upstream `NSParameterAssert` preconditions.
    ///
    /// Mirrors `- (void)appendInputNodePathControlItem:(VLCInputNodePathControlItem *)inputNodePathControlItem`.
    pub fn append_input_node_path_control_item(
        &mut self,
        input_node_path_control_item: VlcInputNodePathControlItem,
    ) -> VlcResult<()> {
        if input_node_path_control_item
            .accessibility_description
            .is_empty()
        {
            return Err(VlcError::InvalidArg(
                "inputNodePathControlItem accessibility_description must not be empty".to_string(),
            ));
        }

        let key = input_node_path_control_item
            .accessibility_description
            .clone();
        let path_item = input_node_path_control_item.as_path_control_item();
        self.input_node_path_control_items
            .insert(key, input_node_path_control_item);
        self.path_items.push(path_item);
        Ok(())
    }

    /// Clears all breadcrumb items and resets the backing lookup table.
    ///
    /// Mirrors `- (void)clearInputNodePathControlItems`.
    pub fn clear_input_node_path_control_items(&mut self) {
        self.input_node_path_control_items.clear();
        self.path_items.clear();
    }

    /// Removes all path control items appearing after `item` in display order
    /// and evicts their keys from the backing lookup table.
    ///
    /// If `item` has an empty accessibility description or is not present in the
    /// current path, this method performs no changes.
    ///
    /// Mirrors `- (void)clearPathControlItemsAheadOf:(NSPathControlItem *)item`.
    pub fn clear_path_control_items_ahead_of(&mut self, item: &VlcPathControlItem) {
        if item.accessibility_description.is_empty() {
            return;
        }

        let Some(index_of_item) = self
            .path_items
            .iter()
            .position(|search| search.accessibility_description == item.accessibility_description)
        else {
            return;
        };

        let keep_len = index_of_item + 1;
        for removed in self.path_items.drain(keep_len..) {
            self.input_node_path_control_items
                .remove(&removed.accessibility_description);
        }
    }

    /// Replaces the entire breadcrumb with the given ordered items, rebuilding
    /// the backing lookup table. Used when restoring a navigation state.
    ///
    /// Mirrors `- (void)setPathWithInputNodePathControlItems:(NSArray<VLCInputNodePathControlItem *> *)items`.
    pub fn set_path_with_input_node_path_control_items<I>(&mut self, items: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = VlcInputNodePathControlItem>,
    {
        let collected: Vec<VlcInputNodePathControlItem> = items.into_iter().collect();
        if collected
            .iter()
            .any(|item| item.accessibility_description.is_empty())
        {
            return Err(VlcError::InvalidArg(
                "all items in set_path_with_input_node_path_control_items must have non-empty accessibility_description"
                    .to_string(),
            ));
        }

        self.clear_input_node_path_control_items();
        for item in collected {
            self.append_input_node_path_control_item(item)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_ordered_items_preserve_display_order() {
        let mut control = VlcInputNodePathControl::new();
        let root = VlcInputNodePathControlItem::new("node-root", "Local Network")
            .with_node_mrl("upnp://");
        let server = VlcInputNodePathControlItem::new("node-server", "MediaServer")
            .with_node_mrl("upnp://server");
        let folder = VlcInputNodePathControlItem::new("node-folder", "Movies")
            .with_node_mrl("upnp://server/movies");

        control
            .append_input_node_path_control_item(root.clone())
            .expect("root should append");
        control
            .append_input_node_path_control_item(server.clone())
            .expect("server should append");
        control
            .append_input_node_path_control_item(folder.clone())
            .expect("folder should append");

        assert_eq!(control.input_node_path_control_items().len(), 3);
        assert_eq!(control.path_items().len(), 3);
        assert_eq!(
            control.ordered_input_node_path_control_items(),
            vec![&root, &server, &folder]
        );
    }

    #[test]
    fn append_rejects_empty_accessibility_description() {
        let mut control = VlcInputNodePathControl::new();
        let invalid = VlcInputNodePathControlItem::new("", "Invalid");

        let err = control
            .append_input_node_path_control_item(invalid)
            .expect_err("empty accessibility_description must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(control.path_items().is_empty());
        assert!(control.input_node_path_control_items().is_empty());
    }

    #[test]
    fn clear_path_control_items_ahead_of_truncates_trailing_items() {
        let mut control = VlcInputNodePathControl::new();
        let a = VlcInputNodePathControlItem::new("id-a", "A");
        let b = VlcInputNodePathControlItem::new("id-b", "B");
        let c = VlcInputNodePathControlItem::new("id-c", "C");

        control
            .set_path_with_input_node_path_control_items([a.clone(), b, c])
            .expect("initial path should succeed");

        // No-op for empty key or missing item.
        control.clear_path_control_items_ahead_of(&VlcPathControlItem::new("", "Empty"));
        control.clear_path_control_items_ahead_of(&VlcPathControlItem::new("missing", "Missing"));
        assert_eq!(control.ordered_input_node_path_control_items().len(), 3);

        // Truncate ahead of A.
        control.clear_path_control_items_ahead_of(&a.as_path_control_item());
        assert_eq!(control.ordered_input_node_path_control_items(), vec![&a]);
        assert_eq!(control.input_node_path_control_items().len(), 1);
        assert!(!control.input_node_path_control_items().contains_key("id-b"));
        assert!(!control.input_node_path_control_items().contains_key("id-c"));
    }

    #[test]
    fn set_path_and_clear_rebuild_state_atomically() {
        let mut control = VlcInputNodePathControl::new();
        let old = VlcInputNodePathControlItem::new("old-id", "Old");
        control
            .append_input_node_path_control_item(old)
            .expect("old item should append");

        // Invalid batch does not wipe existing items.
        let invalid_batch = [
            VlcInputNodePathControlItem::new("new-1", "New 1"),
            VlcInputNodePathControlItem::new("", "Bad"),
        ];
        assert!(control
            .set_path_with_input_node_path_control_items(invalid_batch)
            .is_err());
        assert_eq!(control.path_items().len(), 1);

        // Valid batch replaces everything cleanly.
        let new_1 = VlcInputNodePathControlItem::new("new-1", "New 1");
        let new_2 = VlcInputNodePathControlItem::new("new-2", "New 2");
        control
            .set_path_with_input_node_path_control_items([new_1.clone(), new_2.clone()])
            .expect("valid batch should succeed");
        assert_eq!(
            control.ordered_input_node_path_control_items(),
            vec![&new_1, &new_2]
        );
        assert!(!control.input_node_path_control_items().contains_key("old-id"));

        control.clear_input_node_path_control_items();
        assert!(control.path_items().is_empty());
        assert!(control.input_node_path_control_items().is_empty());
        assert!(control.ordered_input_node_path_control_items().is_empty());
    }
}
