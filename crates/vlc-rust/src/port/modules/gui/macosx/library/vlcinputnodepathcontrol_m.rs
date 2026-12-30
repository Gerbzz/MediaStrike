//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputNodePathControl.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCInputNodePathControl.m` (and `VLCInputNodePathControl.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (with MediaStrike `vlc-rust` crate provenance LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Manages breadcrumb navigation items (`NSPathControl` / `VLCInputNodePathControlItem`)
//! and their backing accessibility-description-keyed lookup table for media library
//! input-node traversal.

use std::collections::HashMap;

use crate::prelude::*;

/// Minimal representation of an icon image attached to a path control item
/// (mirrors Cocoa `NSImage` fields used by `VLCInputNodePathControl`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPathControlImage {
    /// Optional image resource name (e.g. `NSFolderName` / folder icon).
    pub name: Option<String>,
    /// Accessibility description used as the unique item identifier across copied `NSPathControlItem`s.
    pub accessibility_description: Option<String>,
}

impl VlcPathControlImage {
    /// Creates an image carrying a non-empty accessibility description identifier.
    pub fn new(accessibility_description: impl Into<String>) -> Self {
        Self {
            name: None,
            accessibility_description: Some(accessibility_description.into()),
        }
    }

    /// Creates an image with an explicit name and optional accessibility description.
    pub fn with_name(
        name: impl Into<String>,
        accessibility_description: Option<String>,
    ) -> Self {
        Self {
            name: Some(name.into()),
            accessibility_description,
        }
    }

    /// Returns the accessibility description slice if present.
    pub fn accessibility_description(&self) -> Option<&str> {
        self.accessibility_description.as_deref()
    }
}

/// Base path control breadcrumb entry (mirrors `NSPathControlItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcPathControlItem {
    /// Display title shown in the breadcrumb bar.
    pub title: String,
    /// Optional icon image whose `accessibility_description` identifies the node.
    pub image: Option<VlcPathControlImage>,
}

impl VlcPathControlItem {
    /// Constructs a path control item with a title and optional image.
    pub fn new(title: impl Into<String>, image: Option<VlcPathControlImage>) -> Self {
        Self {
            title: title.into(),
            image,
        }
    }

    /// Returns the item's `image.accessibilityDescription`, if both image and description exist.
    pub fn accessibility_description(&self) -> Option<&str> {
        self.image
            .as_ref()
            .and_then(VlcPathControlImage::accessibility_description)
    }
}

/// Lightweight metadata descriptor representing the underlying `VLCInputNode` / `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNodeRef {
    /// Display name of the input item.
    pub name: String,
    /// Unique media/filesystem path of the input item.
    pub path: String,
    /// Associated VLC metadata fields.
    pub meta: VlcMeta,
}

impl VlcInputNodeRef {
    /// Creates a new input node reference from display name and media path.
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Breadcrumb entry bound to an input node (mirrors `VLCInputNodePathControlItem`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNodePathControlItem {
    /// Display title of the path control item.
    pub title: String,
    /// Icon image carrying the unique `accessibility_description` key.
    pub image: Option<VlcPathControlImage>,
    /// Underlying input node represented by this breadcrumb item.
    pub input_node: Option<VlcInputNodeRef>,
}

impl VlcInputNodePathControlItem {
    /// Prefix used by `VLCInputNodePathControlItem.accessibilityDescriptionPrefix`.
    pub const ACCESSIBILITY_DESCRIPTION_PREFIX: &'static str = "Thumbnail for media location";

    /// Constructs a `VlcInputNodePathControlItem` explicitly.
    pub fn new(
        title: impl Into<String>,
        image: Option<VlcPathControlImage>,
        input_node: Option<VlcInputNodeRef>,
    ) -> Self {
        Self {
            title: title.into(),
            image,
            input_node,
        }
    }

    /// Initializes a path control item from an input node, matching `initWithInputNode:`.
    pub fn from_input_node(input_node: VlcInputNodeRef) -> Self {
        let accessibility_desc = format!(
            "{}: {}",
            Self::ACCESSIBILITY_DESCRIPTION_PREFIX,
            input_node.path
        );
        let title = input_node.name.clone();
        Self {
            title,
            image: Some(VlcPathControlImage::with_name(
                "NSFolderName",
                Some(accessibility_desc),
            )),
            input_node: Some(input_node),
        }
    }

    /// Returns the item's `image.accessibilityDescription`, if present.
    pub fn accessibility_description(&self) -> Option<&str> {
        self.image
            .as_ref()
            .and_then(VlcPathControlImage::accessibility_description)
    }

    /// Projects this item into a base `VlcPathControlItem` (matching Cocoa `NSPathControl.pathItems`).
    pub fn as_path_control_item(&self) -> VlcPathControlItem {
        VlcPathControlItem {
            title: self.title.clone(),
            image: self.image.clone(),
        }
    }
}

/// Pure-Rust port of `VLCInputNodePathControl`.
///
/// Maintains both the ordered list of displayed `path_items` and a dictionary
/// (`input_node_path_control_items`) mapping `image.accessibility_description`
/// back to the full `VlcInputNodePathControlItem`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VLCInputNodePathControl {
    input_node_path_control_items: HashMap<String, VlcInputNodePathControlItem>,
    path_items: Vec<VlcPathControlItem>,
}

/// Idiomatic Rust alias for `VLCInputNodePathControl`.
pub type VlcInputNodePathControl = VLCInputNodePathControl;

impl VLCInputNodePathControl {
    /// Creates an empty `VLCInputNodePathControl`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the backing dictionary keyed by `image.accessibility_description`.
    pub fn input_node_path_control_items(&self) -> &HashMap<String, VlcInputNodePathControlItem> {
        &self.input_node_path_control_items
    }

    /// Returns the ordered breadcrumb `NSPathControlItem` list.
    pub fn path_items(&self) -> &[VlcPathControlItem] {
        &self.path_items
    }

    /// Appends a `VlcInputNodePathControlItem` to the path control and indexes it
    /// by its `image.accessibility_description`.
    ///
    /// Mirrors `- (void)appendInputNodePathControlItem:(VLCInputNodePathControlItem *)inputNodePathControlItem`,
    /// returning `VlcError::InvalidArg` if the image or accessibility description is missing or empty.
    pub fn append_input_node_path_control_item(
        &mut self,
        input_node_path_control_item: VlcInputNodePathControlItem,
    ) -> VlcResult<()> {
        let image = input_node_path_control_item.image.as_ref().ok_or_else(|| {
            VlcError::InvalidArg("inputNodePathControlItem.image must not be nil".to_owned())
        })?;

        let key = image.accessibility_description.as_deref().ok_or_else(|| {
            VlcError::InvalidArg(
                "inputNodePathControlItem.image.accessibilityDescription must not be nil".to_owned(),
            )
        })?;

        if key.is_empty() {
            return Err(VlcError::InvalidArg(
                "inputNodePathControlItem.image.accessibilityDescription must not be empty"
                    .to_owned(),
            ));
        }

        let path_item = input_node_path_control_item.as_path_control_item();
        self.input_node_path_control_items
            .insert(key.to_owned(), input_node_path_control_item);
        self.path_items.push(path_item);
        Ok(())
    }

    /// Clears all stored `VlcInputNodePathControlItem` entries and displayed `path_items`.
    ///
    /// Mirrors `- (void)clearInputNodePathControlItems`.
    pub fn clear_input_node_path_control_items(&mut self) {
        self.input_node_path_control_items = HashMap::new();
        self.path_items = Vec::new();
    }

    /// Removes all path items occurring after `item` in `path_items` as well as their
    /// corresponding entries in `input_node_path_control_items`.
    ///
    /// Mirrors `- (void)clearPathControlItemsAheadOf:(NSPathControlItem *)item`.
    pub fn clear_path_control_items_ahead_of(&mut self, item: &VlcPathControlItem) {
        let Some(target_desc) = item.accessibility_description() else {
            return;
        };
        if target_desc.is_empty() {
            return;
        }

        let Some(index_of_item) = self
            .path_items
            .iter()
            .position(|search_item| search_item.accessibility_description() == Some(target_desc))
        else {
            return;
        };

        let item_ids_to_remove: Vec<String> = self.path_items[index_of_item + 1..]
            .iter()
            .filter_map(|search_item| search_item.accessibility_description().map(str::to_owned))
            .collect();

        self.path_items.truncate(index_of_item + 1);
        for key in item_ids_to_remove {
            self.input_node_path_control_items.remove(&key);
        }
    }

    /// Returns the path items in display order, resolved back to their
    /// `VlcInputNodePathControlItem` instances.
    ///
    /// Mirrors `@property (readonly) NSArray<VLCInputNodePathControlItem *> *orderedInputNodePathControlItems`.
    pub fn ordered_input_node_path_control_items(&self) -> Vec<&VlcInputNodePathControlItem> {
        let mut ordered = Vec::with_capacity(self.path_items.len());
        for item in &self.path_items {
            if let Some(input_node_item) = item
                .accessibility_description()
                .and_then(|key| self.input_node_path_control_items.get(key))
            {
                ordered.push(input_node_item);
            }
        }
        ordered
    }

    /// Replaces the entire breadcrumb with the given ordered items, clearing
    /// any previous state and rebuilding the backing lookup table.
    ///
    /// Mirrors `- (void)setPathWithInputNodePathControlItems:(NSArray<VLCInputNodePathControlItem *> *)items`.
    pub fn set_path_with_input_node_path_control_items<I>(&mut self, items: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = VlcInputNodePathControlItem>,
    {
        self.clear_input_node_path_control_items();
        for item in items {
            self.append_input_node_path_control_item(item)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(name: &str, path: &str) -> VlcInputNodePathControlItem {
        VlcInputNodePathControlItem::from_input_node(VlcInputNodeRef::new(name, path))
    }

    #[test]
    fn append_and_ordered_items_preserve_display_order() {
        let mut ctrl = VLCInputNodePathControl::new();
        let root = make_item("Media", "/media");
        let music = make_item("Music", "/media/music");
        let rock = make_item("Rock", "/media/music/rock");

        ctrl.append_input_node_path_control_item(root).unwrap();
        ctrl.append_input_node_path_control_item(music).unwrap();
        ctrl.append_input_node_path_control_item(rock).unwrap();

        let ordered: Vec<&str> = ctrl
            .ordered_input_node_path_control_items()
            .into_iter()
            .map(|item| item.title.as_str())
            .collect();
        assert_eq!(ordered, vec!["Media", "Music", "Rock"]);
        assert_eq!(ctrl.path_items().len(), 3);
        assert_eq!(ctrl.input_node_path_control_items().len(), 3);
    }

    #[test]
    fn append_rejects_missing_or_empty_accessibility_description() {
        let mut ctrl = VLCInputNodePathControl::new();

        let no_image = VlcInputNodePathControlItem::new("NoImage", None, None);
        assert!(matches!(
            ctrl.append_input_node_path_control_item(no_image),
            Err(VlcError::InvalidArg(_))
        ));

        let no_desc = VlcInputNodePathControlItem::new(
            "NoDesc",
            Some(VlcPathControlImage::with_name("NSFolderName", None)),
            None,
        );
        assert!(matches!(
            ctrl.append_input_node_path_control_item(no_desc),
            Err(VlcError::InvalidArg(_))
        ));

        let empty_desc = VlcInputNodePathControlItem::new(
            "EmptyDesc",
            Some(VlcPathControlImage::new("")),
            None,
        );
        assert!(matches!(
            ctrl.append_input_node_path_control_item(empty_desc),
            Err(VlcError::InvalidArg(_))
        ));

        assert!(ctrl.path_items().is_empty());
        assert!(ctrl.input_node_path_control_items().is_empty());
    }

    #[test]
    fn clear_ahead_of_item_truncates_tail_and_updates_lookup_map() {
        let mut ctrl = VLCInputNodePathControl::new();
        let a = make_item("Root", "/root");
        let b = make_item("Videos", "/root/videos");
        let c = make_item("Movies", "/root/videos/movies");
        let d = make_item("SciFi", "/root/videos/movies/scifi");

        let clicked_copy = b.as_path_control_item();
        ctrl.set_path_with_input_node_path_control_items([a, b, c, d])
            .unwrap();

        ctrl.clear_path_control_items_ahead_of(&clicked_copy);

        let titles: Vec<&str> = ctrl
            .ordered_input_node_path_control_items()
            .into_iter()
            .map(|item| item.title.as_str())
            .collect();
        assert_eq!(titles, vec!["Root", "Videos"]);
        assert_eq!(ctrl.path_items().len(), 2);
        assert_eq!(ctrl.input_node_path_control_items().len(), 2);
        assert!(!ctrl.input_node_path_control_items().contains_key(
            "Thumbnail for media location: /root/videos/movies"
        ));
    }

    #[test]
    fn clear_ahead_of_handles_empty_missing_and_last_item_safely() {
        let mut ctrl = VLCInputNodePathControl::new();
        let a = make_item("Root", "/root");
        let b = make_item("Audio", "/root/audio");
        let last_copy = b.as_path_control_item();

        ctrl.set_path_with_input_node_path_control_items([a, b])
            .unwrap();

        // Empty accessibility description is a no-op.
        let empty = VlcPathControlItem::new("Empty", Some(VlcPathControlImage::new("")));
        ctrl.clear_path_control_items_ahead_of(&empty);
        assert_eq!(ctrl.path_items().len(), 2);

        // Unknown item is a no-op.
        let unknown = make_item("Unknown", "/unknown").as_path_control_item();
        ctrl.clear_path_control_items_ahead_of(&unknown);
        assert_eq!(ctrl.path_items().len(), 2);

        // Last item leaves path intact.
        ctrl.clear_path_control_items_ahead_of(&last_copy);
        assert_eq!(ctrl.path_items().len(), 2);
        assert_eq!(ctrl.input_node_path_control_items().len(), 2);

        // Clear all resets both containers.
        ctrl.clear_input_node_path_control_items();
        assert!(ctrl.path_items().is_empty());
        assert!(ctrl.input_node_path_control_items().is_empty());
    }
}
