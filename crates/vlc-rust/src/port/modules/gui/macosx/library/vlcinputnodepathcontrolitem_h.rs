//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCInputNodePathControlItem.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's `LGPL-2.1-or-later` / `GPL-2.0-or-later` upstream provenance).
//!
//! Declares [`VlcInputNodePathControlItem`], a pure-Rust representation of the macOS
//! `NSPathControlItem` specialization that associates a path control breadcrumb item
//! with a [`VlcInputNode`] and a deterministic accessibility description prefix.

use std::fmt;

use crate::prelude::*;

/// Standard folder icon identifier corresponding to AppKit's `NSImageNameFolder`.
pub const NS_IMAGE_NAME_FOLDER: &str = "NSFolder";

/// Accessibility description prefix matching
/// `+[VLCInputNodePathControlItem accessibilityDescriptionPrefix]`.
pub const ACCESSIBILITY_DESCRIPTION_PREFIX: &str = "Thumbnail for media location";

/// Minimal pure-Rust representation of `VLCInputItem` referenced by [`VlcInputNode`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    /// Display name of the input item (`inputItem.name`).
    pub name: String,
    /// Filesystem or media location path (`inputItem.path`).
    pub path: String,
    /// Optional associated metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl VlcInputItem {
    /// Creates a new [`VlcInputItem`] with the given display name and path.
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of the forward-declared `@class VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNode {
    /// Underlying input item (`@property (readonly, nullable) VLCInputItem *inputItem`).
    pub input_item: Option<VlcInputItem>,
    /// Child nodes in the input item tree (`@property (readonly, nullable) NSArray<VLCInputNode *> *children`).
    pub children: Vec<VlcInputNode>,
}

impl VlcInputNode {
    /// Creates a [`VlcInputNode`] wrapping an optional [`VlcInputItem`].
    pub fn new(input_item: Option<VlcInputItem>) -> Self {
        Self {
            input_item,
            children: Vec::new(),
        }
    }

    /// Creates a [`VlcInputNode`] from a concrete [`VlcInputItem`].
    pub fn with_item(item: VlcInputItem) -> Self {
        Self::new(Some(item))
    }

    /// Returns a reference to the underlying [`VlcInputItem`], if present.
    pub fn input_item(&self) -> Option<&VlcInputItem> {
        self.input_item.as_ref()
    }

    /// Returns the number of direct child nodes (`numberOfChildren`).
    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }

    /// Returns the slice of child nodes (`children`).
    pub fn children(&self) -> &[VlcInputNode] {
        &self.children
    }

    /// Clears cached child nodes (`clearChildrenCache`).
    pub fn clear_children_cache(&mut self) {
        self.children.clear();
    }
}

/// Trait modeling the `NSPathControlItem` interface inherited by
/// `VLCInputNodePathControlItem`.
pub trait PathControlItem {
    /// Returns the breadcrumb display title (`title`).
    fn title(&self) -> &str;

    /// Sets the breadcrumb display title (`setTitle:`).
    fn set_title(&mut self, title: impl Into<String>);

    /// Returns the associated icon/image identifier (`image`), if set.
    fn image_name(&self) -> Option<&str>;

    /// Returns the accessibility description attached to the item's image.
    fn image_accessibility_description(&self) -> Option<&str>;
}

/// Pure-Rust port of `@interface VLCInputNodePathControlItem : NSPathControlItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNodePathControlItem {
    input_node: VlcInputNode,
    title: String,
    image_name: Option<String>,
    image_accessibility_description: Option<String>,
}

impl VlcInputNodePathControlItem {
    /// Class-level accessibility description prefix
    /// (`@property (class, readonly) NSString *accessibilityDescriptionPrefix`).
    pub const ACCESSIBILITY_DESCRIPTION_PREFIX: &'static str = ACCESSIBILITY_DESCRIPTION_PREFIX;

    /// Returns the class-level accessibility description prefix string.
    pub const fn accessibility_description_prefix() -> &'static str {
        Self::ACCESSIBILITY_DESCRIPTION_PREFIX
    }

    /// Formats the accessibility description used to identify the clicked path item
    /// (`"<accessibilityDescriptionPrefix>: <path>"`).
    pub fn format_accessibility_description(path: &str) -> String {
        format!("{}: {}", Self::accessibility_description_prefix(), path)
    }

    /// Extracts the media path from a formatted accessibility description if it
    /// starts with [`Self::accessibility_description_prefix`].
    pub fn parse_path_from_accessibility_description(description: &str) -> Option<&str> {
        let rest = description.strip_prefix(Self::accessibility_description_prefix())?;
        rest.strip_prefix(": ")
    }

    /// Initializes a [`VlcInputNodePathControlItem`] from a [`VlcInputNode`]
    /// (`- (instancetype)initWithInputNode:(VLCInputNode *)inputNode`).
    ///
    /// Returns [`VlcError::InvalidArg`] if `input_node.input_item` is `None`.
    pub fn init_with_input_node(input_node: VlcInputNode) -> VlcResult<Self> {
        let input_item = input_node.input_item().ok_or_else(|| {
            VlcError::InvalidArg("VlcInputNode has no input_item".to_string())
        })?;

        let title = input_item.name.clone();
        let image_accessibility_description =
            Some(Self::format_accessibility_description(&input_item.path));

        Ok(Self {
            input_node,
            title,
            image_name: Some(NS_IMAGE_NAME_FOLDER.to_string()),
            image_accessibility_description,
        })
    }

    /// Convenience constructor alias for [`Self::init_with_input_node`].
    pub fn new(input_node: VlcInputNode) -> VlcResult<Self> {
        Self::init_with_input_node(input_node)
    }

    /// Returns the associated [`VlcInputNode`] (`@property (readonly) VLCInputNode *inputNode`).
    pub fn input_node(&self) -> &VlcInputNode {
        &self.input_node
    }
}

impl PathControlItem for VlcInputNodePathControlItem {
    fn title(&self) -> &str {
        &self.title
    }

    fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    fn image_name(&self) -> Option<&str> {
        self.image_name.as_deref()
    }

    fn image_accessibility_description(&self) -> Option<&str> {
        self.image_accessibility_description.as_deref()
    }
}

impl fmt::Display for VlcInputNodePathControlItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.input_node.input_item() {
            Some(item) => write!(f, "path: {}", item.path),
            None => write!(f, "no input node"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accessibility_description_prefix_and_roundtrip() {
        assert_eq!(
            VlcInputNodePathControlItem::accessibility_description_prefix(),
            "Thumbnail for media location"
        );
        let desc = VlcInputNodePathControlItem::format_accessibility_description("/Users/vlc/Music");
        assert_eq!(desc, "Thumbnail for media location: /Users/vlc/Music");
        assert_eq!(
            VlcInputNodePathControlItem::parse_path_from_accessibility_description(&desc),
            Some("/Users/vlc/Music")
        );
        assert_eq!(
            VlcInputNodePathControlItem::parse_path_from_accessibility_description("Unrelated: /tmp"),
            None
        );
    }

    #[test]
    fn test_init_with_input_node_populates_properties() {
        let item = VlcInputItem::new("Movies", "/Volumes/Media/Movies");
        let node = VlcInputNode::with_item(item);
        let control_item =
            VlcInputNodePathControlItem::init_with_input_node(node).expect("valid input node");

        assert_eq!(control_item.title(), "Movies");
        assert_eq!(control_item.image_name(), Some(NS_IMAGE_NAME_FOLDER));
        assert_eq!(
            control_item.image_accessibility_description(),
            Some("Thumbnail for media location: /Volumes/Media/Movies")
        );
        assert_eq!(
            control_item.input_node().input_item().map(|i| i.path.as_str()),
            Some("/Volumes/Media/Movies")
        );
        assert_eq!(control_item.to_string(), "path: /Volumes/Media/Movies");
    }

    #[test]
    fn test_init_with_missing_input_item_returns_invalid_arg() {
        let empty_node = VlcInputNode::new(None);
        let err = VlcInputNodePathControlItem::init_with_input_node(empty_node)
            .expect_err("node without input_item must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn test_children_cache_and_title_update() {
        let child = VlcInputNode::with_item(VlcInputItem::new("Clips", "/Media/Clips"));
        let mut parent = VlcInputNode::with_item(VlcInputItem::new("Media", "/Media"));
        parent.children.push(child);
        assert_eq!(parent.number_of_children(), 1);
        assert_eq!(parent.children().len(), 1);

        let mut control_item =
            VlcInputNodePathControlItem::new(parent.clone()).expect("valid parent node");
        control_item.set_title("Media Library");
        assert_eq!(control_item.title(), "Media Library");

        parent.clear_children_cache();
        assert_eq!(parent.number_of_children(), 0);
    }
}
